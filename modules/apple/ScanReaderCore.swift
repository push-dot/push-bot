import CoreGraphics
import CoreImage
import Foundation
import ImageIO
import PDFKit
import Vision

let maxScanPages = 20
let maxVisionPages = 100
let minReadableChars = 20
private let renderDPI: CGFloat = 200
private let maxLongSide: CGFloat = 2600

struct ScannedPage {
    let index: Int
    let chars: Int
    let picture: Bool
    var text: String
    var scanned: Bool
    var blank: Bool
}

struct ScannedDocument {
    let pageCount: Int
    let pages: [ScannedPage]
    let scan: Bool
}

struct PageInfo {
    let index: Int
    let chars: Int
    let picture: Bool
    let text: String
}

struct RecognizedPiece {
    let text: String
    let box: CGRect
}

enum ScanFailure: Error {
    case encrypted
    case broken
    case pageLimit(pageCount: Int, candidates: Int)
    case tooLarge
    case cancelled
    case read
}

enum ScanReaderCore {
    static func pageInfo(url: URL) throws -> (pageCount: Int, pages: [PageInfo]) {
        let document = try open(url)
        var pages: [PageInfo] = []
        for index in 0..<document.pageCount {
            guard let page = document.page(at: index) else { throw ScanFailure.broken }
            let text = pageText(page)
            pages.append(
                PageInfo(
                    index: index,
                    chars: readableCount(text),
                    picture: pageHasPicture(page),
                    text: text
                )
            )
        }
        return (document.pageCount, pages)
    }

    static func readPDF(
        url: URL,
        onPages: (Int, Int) -> Void,
        onProgress: (Int, Int) -> Void,
        shouldCancel: () -> Bool
    ) throws -> ScannedDocument {
        let document = try open(url)
        var pages: [ScannedPage] = []
        for index in 0..<document.pageCount {
            try autoreleasepool {
                if shouldCancel() { throw ScanFailure.cancelled }
                guard let page = document.page(at: index) else { throw ScanFailure.broken }
                let text = pageText(page)
                pages.append(
                    ScannedPage(
                        index: index,
                        chars: readableCount(text),
                        picture: pageHasPicture(page),
                        text: text,
                        scanned: false,
                        blank: false
                    )
                )
            }
        }
        let vision = pages.indices.filter {
            pages[$0].chars < minReadableChars || pages[$0].picture
        }
        onPages(document.pageCount, vision.count)
        let scans = vision.filter { pages[$0].chars < minReadableChars }.count
        if scans > maxScanPages || vision.count > maxVisionPages {
            throw ScanFailure.pageLimit(pageCount: document.pageCount, candidates: scans > maxScanPages ? scans : vision.count)
        }
        var scan = false
        var visionIndex = 0
        for index in vision {
            if shouldCancel() { throw ScanFailure.cancelled }
            visionIndex += 1
            onProgress(visionIndex, vision.count)
            try autoreleasepool {
                guard let page = document.page(at: pages[index].index), let image = render(page) else {
                    throw ScanFailure.read
                }
                var best = try recognizePieces(image: image, orientation: .up)
                var bestText = orderedText(best)
                if readableCount(bestText) < minReadableChars {
                    for orientation in [CGImagePropertyOrientation.right, .left, .down] {
                        let pieces = try recognizePieces(image: image, orientation: orientation)
                        let text = orderedText(pieces)
                        if readableCount(text) > readableCount(bestText) {
                            best = pieces
                            bestText = text
                        }
                    }
                }
                if pages[index].chars >= minReadableChars && pages[index].picture {
                    for orientation in [CGImagePropertyOrientation.right, .left, .down] {
                        let turned = orderedText(try recognizePieces(image: image, orientation: orientation))
                        bestText = joinedLines(bestText, turned)
                    }
                }
                let found = !isWhitespaceOnly(bestText)
                let pdfText = pages[index].text
                if pages[index].chars < minReadableChars {
                    let blank = !found && !pages[index].picture
                    pages[index].blank = blank
                    pages[index].scanned = !blank
                    if found {
                        pages[index].text = readableCount(pdfText) == 0 ? bestText : pdfText + "\n" + bestText
                    } else {
                        pages[index].text = pdfText
                    }
                    if pages[index].scanned {
                        scan = true
                    }
                } else if found {
                    pages[index].text = joinedLines(pdfText, bestText)
                }
            }
        }
        return ScannedDocument(
            pageCount: document.pageCount,
            pages: pages,
            scan: scan
        )
    }

    static func rotated(_ image: CGImage, quarterTurns: Int) -> CGImage? {
        let turns = ((quarterTurns % 4) + 4) % 4
        if turns == 0 {
            return image
        }
        let orientation: CGImagePropertyOrientation
        switch turns {
        case 1:
            orientation = .right
        case 2:
            orientation = .down
        default:
            orientation = .left
        }
        let rotated = CIImage(cgImage: image).oriented(orientation)
        let context = CIContext(options: [.useSoftwareRenderer: false])
        return context.createCGImage(rotated, from: rotated.extent)
    }

    static func boxFromRotated(_ box: CGRect, quarterTurns: Int) -> CGRect {
        switch ((quarterTurns % 4) + 4) % 4 {
        case 1:
            return CGRect(
                x: 1 - box.minY - box.height,
                y: box.minX,
                width: box.height,
                height: box.width
            )
        case 2:
            return CGRect(
                x: 1 - box.minX - box.width,
                y: 1 - box.minY - box.height,
                width: box.width,
                height: box.height
            )
        case 3:
            return CGRect(
                x: box.minY,
                y: 1 - box.minX - box.width,
                width: box.height,
                height: box.width
            )
        default:
            return box
        }
    }

    static func outputType(_ sourceType: String) -> (uti: String, ext: String) {
        switch sourceType {
        case "public.png":
            return ("public.png", "png")
        case "public.jpeg":
            return ("public.jpeg", "jpg")
        default:
            return ("public.png", "png")
        }
    }

    static func recognizePieces(image: CGImage, orientation: CGImagePropertyOrientation) throws -> [RecognizedPiece] {
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        request.recognitionLanguages = ["ko-KR", "en-US"]
        request.usesLanguageCorrection = false
        let handler = VNImageRequestHandler(cgImage: image, orientation: orientation, options: [:])
        do {
            try handler.perform([request])
        } catch {
            throw ScanFailure.read
        }
        return (request.results ?? []).compactMap { observation in
            guard let candidate = observation.topCandidates(1).first else { return nil }
            return RecognizedPiece(text: candidate.string, box: observation.boundingBox)
        }
    }

    static func orderedText(_ pieces: [RecognizedPiece]) -> String {
        struct Line {
            var y: CGFloat
            var height: CGFloat
            var pieces: [RecognizedPiece]
        }
        var lines: [Line] = []
        for piece in pieces.sorted(by: { $0.box.midY > $1.box.midY }) {
            if let index = lines.firstIndex(where: {
                abs($0.y - piece.box.midY) <= 0.5 * max($0.height, piece.box.height)
            }) {
                lines[index].pieces.append(piece)
            } else {
                lines.append(Line(y: piece.box.midY, height: piece.box.height, pieces: [piece]))
            }
        }
        return lines.map { line in
            line.pieces
                .sorted { $0.box.minX < $1.box.minX }
                .map(\.text)
                .joined(separator: " ")
        }
        .joined(separator: "\n")
    }

    static func readableCount(_ text: String) -> Int {
        text.reduce(0) { $0 + ($1.isWhitespace ? 0 : 1) }
    }

    private static func isWhitespaceOnly(_ text: String) -> Bool {
        text.allSatisfy { $0.isWhitespace }
    }

    private static func open(_ url: URL) throws -> PDFDocument {
        guard let document = PDFDocument(url: url) else { throw ScanFailure.broken }
        if document.isLocked { throw ScanFailure.encrypted }
        if document.pageCount == 0 { throw ScanFailure.broken }
        return document
    }

    static func render(_ page: PDFPage) -> CGImage? {
        var box: PDFDisplayBox = .cropBox
        var bounds = page.bounds(for: box)
        if bounds.isEmpty {
            box = .mediaBox
            bounds = page.bounds(for: box)
        }
        if bounds.isEmpty { return nil }
        let rotation = ((page.rotation % 360) + 360) % 360
        let rotated = rotation == 90 || rotation == 270
        let size = rotated ? CGSize(width: bounds.height, height: bounds.width) : bounds.size
        var scale = renderDPI / 72
        if max(size.width, size.height) * scale > maxLongSide {
            scale = maxLongSide / max(size.width, size.height)
        }
        let width = max(1, Int((size.width * scale).rounded()))
        let height = max(1, Int((size.height * scale).rounded()))
        guard let context = CGContext(
            data: nil,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
        ) else {
            return nil
        }
        context.setFillColor(CGColor(gray: 1, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        context.scaleBy(x: scale, y: scale)
        page.draw(with: box, to: context)
        return context.makeImage()
    }

    private static func pageText(_ page: PDFPage) -> String {
        var parts: [String] = []
        let text = page.string ?? ""
        if !text.isEmpty {
            parts.append(text)
        }
        for annotation in page.annotations where annotation.type != "Link" {
            if let contents = annotation.contents, !contents.isEmpty {
                parts.append(contents)
            }
            if let value = annotation.widgetStringValue, !value.isEmpty {
                parts.append(value)
            }
        }
        return parts.joined(separator: "\n")
    }

    private static func pageHasPicture(_ page: PDFPage) -> Bool {
        if page.annotations.contains(where: { $0.type != "Link" }) {
            return true
        }
        guard let cgPage = page.pageRef, let pageDictionary = cgPage.dictionary else {
            return true
        }
        var contents: CGPDFObjectRef?
        if !CGPDFDictionaryGetObject(pageDictionary, "Contents", &contents) {
            return false
        }
        let content = CGPDFContentStreamCreateWithPage(cgPage)
        let probe = PictureProbe()
        probe.scan(content)
        CGPDFContentStreamRelease(content)
        return probe.picture
    }
}

private final class PictureProbe {
    var picture = false
    private var table: CGPDFOperatorTableRef?
    private var depth = 0

    deinit {
        if let table {
            CGPDFOperatorTableRelease(table)
        }
    }

    init() {
        table = CGPDFOperatorTableCreate()
        CGPDFOperatorTableSetCallback(table!, "BI") { scanner, info in
            guard let info else { return }
            let probe = Unmanaged<PictureProbe>.fromOpaque(info).takeUnretainedValue()
            probe.picture = true
            CGPDFScannerStop(scanner)
        }
        CGPDFOperatorTableSetCallback(table!, "Do") { scanner, info in
            guard let info else { return }
            let probe = Unmanaged<PictureProbe>.fromOpaque(info).takeUnretainedValue()
            var name: UnsafePointer<CChar>?
            guard CGPDFScannerPopName(scanner, &name), let name else {
                probe.picture = true
                return
            }
            let content = CGPDFScannerGetContentStream(scanner)
            guard let object = CGPDFContentStreamGetResource(content, "XObject", name) else {
                probe.picture = true
                return
            }
            var stream: CGPDFStreamRef?
            guard CGPDFObjectGetValue(object, .stream, &stream), let stream else {
                probe.picture = true
                return
            }
            guard let dictionary = CGPDFStreamGetDictionary(stream) else {
                probe.picture = true
                return
            }
            var subtype: UnsafePointer<CChar>?
            guard CGPDFDictionaryGetName(dictionary, "Subtype", &subtype), let subtype else {
                probe.picture = true
                return
            }
            let kind = String(cString: subtype)
            if kind == "Image" {
                probe.picture = true
                CGPDFScannerStop(scanner)
                return
            }
            if kind == "Form" {
                var resources: CGPDFDictionaryRef?
                guard CGPDFDictionaryGetDictionary(dictionary, "Resources", &resources), let resources else {
                    probe.picture = true
                    return
                }
                let child = CGPDFContentStreamCreateWithStream(stream, resources, content)
                probe.scan(child)
                CGPDFContentStreamRelease(child)
            }
        }
    }

    func scan(_ content: CGPDFContentStreamRef) {
        if picture {
            return
        }
        if depth > 8 {
            picture = true
            return
        }
        depth += 1
        defer { depth -= 1 }
        let scanner = CGPDFScannerCreate(content, table, Unmanaged.passUnretained(self).toOpaque())
        defer { CGPDFScannerRelease(scanner) }
        if !CGPDFScannerScan(scanner) {
            picture = true
        }
    }
}
