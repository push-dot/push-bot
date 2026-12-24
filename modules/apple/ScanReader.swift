import CoreGraphics
import CoreImage
import Foundation
import ImageIO
import PDFKit
import Vision

private let scanTopic = "scan.progress"
private let maxAnswerBytes = 1024 * 1024
private let maxVisionPages = 20
private let minReadableChars = 20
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
        extraPictures: Bool,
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
            pages[$0].chars < minReadableChars || (extraPictures && pages[$0].picture)
        }
        onPages(document.pageCount, vision.count)
        if vision.count > maxVisionPages {
            throw ScanFailure.pageLimit(pageCount: document.pageCount, candidates: vision.count)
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
                let found = best.contains { !isWhitespaceOnly($0.text) }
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
                    let extra = bestText
                        .split(separator: "\n")
                        .map(String.init)
                        .filter { !pdfText.contains($0) }
                        .joined(separator: "\n")
                    pages[index].text = extra.isEmpty ? pdfText : pdfText + "\n" + extra
                }
            }
        }
        return ScannedDocument(
            pageCount: document.pageCount,
            pages: pages,
            scan: scan
        )
    }

    static func frameCount(url: URL) -> Int {
        CGImageSourceCreateWithURL(url as CFURL, nil).map(CGImageSourceGetCount) ?? 0
    }

    static func orientedImage(url: URL) -> (image: CGImage, type: String)? {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else {
            return nil
        }
        let type = (CGImageSourceGetType(source) as String?) ?? ""
        let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
        let width = (properties?[kCGImagePropertyPixelWidth] as? Int) ?? 0
        let height = (properties?[kCGImagePropertyPixelHeight] as? Int) ?? 0
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: min(max(width, height, 1), 4096),
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else {
            return nil
        }
        return (opaque(image), type)
    }

    private static func opaque(_ image: CGImage) -> CGImage {
        switch image.alphaInfo {
        case .none, .noneSkipLast, .noneSkipFirst:
            return image
        default:
            break
        }
        let width = image.width
        let height = image.height
        guard let context = CGContext(
            data: nil,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
        ) else {
            return image
        }
        context.setFillColor(CGColor(gray: 1, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        return context.makeImage() ?? image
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

final class ScanReader {
    private struct PhotoPiece {
        let index: Int
        let box: CGRect
    }

    private struct Job {
        let id: Int
        var uploadId: String
        var page = 0
        var total = 0
        var pageCount = 0
        var candidates = 0
        var running = true
        var done = false
        var cancelled = false
        var error: String?
    }

    private let context: ExactModuleContext
    private let work = DispatchQueue(label: "app.push.bot.scan.work", qos: .userInitiated)
    private let state = DispatchQueue(label: "app.push.bot.scan.state")
    private var jobs: [String: Job] = [:]
    private var lastJobId: String?
    private var generation = 0
    private var cancelledIds = Set<String>()
    private var temporaryFiles: [String: Set<String>] = [:]
    private var didCleanupOld = false
    private var photos: [String: (path: String, pieces: [PhotoPiece])] = [:]

    init(context: ExactModuleContext) {
        self.context = context
    }

    private func jobKey(_ uploadId: String) -> String {
        uploadId.isEmpty ? "anonymous" : uploadId
    }

    private func updateJob(_ uploadId: String, _ change: (inout Job) -> Void) {
        let key = jobKey(uploadId)
        guard var job = jobs[key] else { return }
        change(&job)
        jobs[key] = job
    }

    func later(_ request: [String: Any], reply: ExactReply) {
        cleanupOldTemporaryFilesOnce()
        guard let op = request["op"] as? String else {
            reply.fail("missing op")
            return
        }
        switch op {
        case "pdfText":
            pdfText(request, reply)
        case "readScan":
            readScan(request, reply)
        case "scanState":
            state.async { self.answerState(request, reply) }
        case "coverPhoto":
            coverPhoto(request, reply)
        case "writeUpload":
            writeUpload(request, reply)
        case "deleteTemp":
            deleteTemp(request, reply)
        case "cancelScan":
            let uploadId = request["id"] as? String ?? ""
            state.async {
                let key = self.jobKey(uploadId)
                if uploadId.isEmpty {
                    if let currentKey = self.lastJobId {
                        self.photos[currentKey] = nil
                    }
                    if let currentKey = self.lastJobId, let current = self.jobs[currentKey], !current.done {
                        self.jobs[currentKey]?.cancelled = true
                        self.jobs[currentKey]?.done = true
                        self.jobs[currentKey]?.running = false
                        let paths = self.takeFiles(for: current.uploadId)
                        self.deleteFiles(paths)
                        self.context.changed(scanTopic)
                    }
                } else {
                    self.cancelledIds.insert(uploadId)
                    if self.jobs[key] != nil {
                        self.jobs[key]?.cancelled = true
                        self.jobs[key]?.done = true
                        self.jobs[key]?.running = false
                        self.context.changed(scanTopic)
                    }
                    let paths = self.takeFiles(for: uploadId)
                    self.deleteFiles(paths)
                }
                if !uploadId.isEmpty {
                    self.photos[key] = nil
                }
                reply.send(["ok": true])
            }
        default:
            reply.fail("unknown op")
        }
    }

    private func pdfText(_ request: [String: Any], _ reply: ExactReply) {
        guard let url = fileURL(request, reply) else { return }
        let uploadId = request["id"] as? String ?? ""
        let includeTexts = (request["texts"] as? Bool) == true
        if !uploadId.isEmpty && state.sync(execute: { cancelledIds.contains(uploadId) }) {
            send(reply, ["ok": false, "error": "cancelled"])
            return
        }
        let key = jobKey(uploadId)
        let generationId = state.sync { () -> Int in
            generation += 1
            jobs[key] = Job(id: generation, uploadId: uploadId)
            lastJobId = key
            return generation
        }
        context.changed(scanTopic)
        work.async {
            do {
                let info = try ScanReaderCore.pageInfo(url: url)
                let candidates = info.pages.filter { $0.chars < minReadableChars }.count
                let pages = info.pages.map { page -> [String: Any] in
                    var item: [String: Any] = [
                        "index": page.index,
                        "chars": page.chars,
                        "picture": page.picture,
                    ]
                    if includeTexts {
                        item["text"] = page.text
                    }
                    return item
                }
                self.state.sync {
                    guard self.jobs[key]?.id == generationId else { return }
                    self.jobs[key]?.pageCount = info.pageCount
                    self.jobs[key]?.candidates = candidates
                    self.jobs[key]?.total = candidates
                    if candidates == 0 || candidates > maxVisionPages {
                        self.jobs[key]?.done = true
                        self.jobs[key]?.running = false
                    }
                }
                self.context.changed(scanTopic)
                self.send(reply, ["ok": true, "pageCount": info.pageCount, "pages": pages])
            } catch let failure as ScanFailure {
                self.state.sync {
                    guard self.jobs[key]?.id == generationId else { return }
                    self.jobs[key]?.done = true
                    self.jobs[key]?.running = false
                    self.jobs[key]?.error = "read"
                }
                self.context.changed(scanTopic)
                self.send(reply, self.failure(failure))
            } catch {
                self.state.sync {
                    guard self.jobs[key]?.id == generationId else { return }
                    self.jobs[key]?.done = true
                    self.jobs[key]?.running = false
                    self.jobs[key]?.error = "read"
                }
                self.context.changed(scanTopic)
                self.send(reply, ["ok": false, "error": "read"])
            }
        }
    }

    private func readScan(_ request: [String: Any], _ reply: ExactReply) {
        guard let url = fileURL(request, reply) else { return }
        let uploadId = request["id"] as? String ?? ""
        if !uploadId.isEmpty && state.sync(execute: { cancelledIds.contains(uploadId) }) {
            send(reply, ["ok": false, "error": "cancelled"])
            return
        }
        let key = jobKey(uploadId)
        let id = state.sync { () -> Int in
            generation += 1
            jobs[key] = Job(id: generation, uploadId: uploadId)
            lastJobId = key
            return generation
        }
        context.changed(scanTopic)
        work.async {
            var answer: [String: Any]
            do {
                let scanned = try ScanReaderCore.readPDF(
                    url: url,
                    extraPictures: (request["code"] as? Bool) == true,
                    onPages: { pageCount, candidates in
                        self.state.sync {
                            guard self.jobs[key]?.id == id else { return }
                            self.jobs[key]?.total = candidates
                            self.jobs[key]?.pageCount = pageCount
                            self.jobs[key]?.candidates = candidates
                            self.jobs[key]?.running = true
                            self.jobs[key]?.done = false
                        }
                        self.context.changed(scanTopic)
                    },
                    onProgress: { page, total in
                        self.state.sync {
                            guard self.jobs[key]?.id == id else { return }
                            self.jobs[key]?.page = page
                            self.jobs[key]?.total = total
                        }
                        self.context.changed(scanTopic)
                    },
                    shouldCancel: {
                        self.state.sync {
                            self.jobs[key]?.id != id
                                || (self.jobs[key]?.cancelled ?? true)
                                || self.cancelledIds.contains(uploadId)
                        }
                    }
                )
                let includeTexts = scanned.scan || (request["texts"] as? Bool) == true
                var result: [String: Any] = [
                    "ok": true,
                    "done": true,
                    "running": false,
                    "scan": scanned.scan,
                    "pageCount": scanned.pageCount,
                ]
                if includeTexts {
                    result["pages"] = scanned.pages.map { page in
                        [
                            "index": page.index,
                            "chars": page.chars,
                            "picture": page.picture,
                            "scanned": page.scanned,
                            "blank": page.blank,
                            "text": page.text,
                        ]
                    }
                }
                if self.fits(result) {
                    answer = result
                    self.state.sync {
                        guard self.jobs[key]?.id == id else { return }
                        self.jobs[key]?.pageCount = scanned.pageCount
                        self.jobs[key]?.candidates = scanned.pages.filter { $0.chars < minReadableChars }.count
                        if scanned.scan {
                            self.jobs[key]?.running = true
                            self.jobs[key]?.done = false
                        } else {
                            self.jobs[key]?.running = false
                            self.jobs[key]?.done = true
                        }
                    }
                } else {
                    answer = ["ok": false, "error": "tooLarge"]
                    self.state.sync {
                        guard self.jobs[key]?.id == id else { return }
                        self.jobs[key]?.running = false
                        self.jobs[key]?.done = true
                        self.jobs[key]?.error = "tooLarge"
                    }
                }
            } catch let failure as ScanFailure {
                answer = self.failure(failure)
                self.state.sync {
                    guard self.jobs[key]?.id == id else { return }
                    self.jobs[key]?.running = false
                    self.jobs[key]?.done = true
                    switch failure {
                    case .encrypted:
                        self.jobs[key]?.error = "encrypted"
                    case .broken:
                        self.jobs[key]?.error = "broken"
                    case .pageLimit(let pageCount, let candidates):
                        self.jobs[key]?.pageCount = pageCount
                        self.jobs[key]?.candidates = candidates
                        self.jobs[key]?.error = "pageLimit"
                    case .tooLarge:
                        self.jobs[key]?.error = "tooLarge"
                    case .cancelled:
                        self.jobs[key]?.error = "cancelled"
                    case .read:
                        self.jobs[key]?.error = "read"
                    }
                }
            } catch {
                answer = ["ok": false, "error": "read"]
                self.state.sync {
                    guard self.jobs[key]?.id == id else { return }
                    self.jobs[key]?.running = false
                    self.jobs[key]?.done = true
                    self.jobs[key]?.error = "read"
                }
            }
            self.context.changed(scanTopic)
            self.send(reply, answer)
        }
    }

    private func answerState(_ request: [String: Any], _ reply: ExactReply) {
        let requested = request["id"] as? String ?? ""
        let key = requested.isEmpty ? lastJobId : jobKey(requested)
        guard let key, let job = jobs[key] else {
            send(reply, ["ok": false, "error": "noScan"])
            return
        }
        let cancelled = job.cancelled || cancelledIds.contains(job.uploadId)
        if cancelled {
            send(reply, [
                "ok": false,
                "id": job.uploadId,
                "done": true,
                "running": false,
                "error": "cancelled",
            ])
            return
        }
        if !job.done {
            send(reply, [
                "ok": true,
                "id": job.uploadId,
                "done": false,
                "running": job.running,
                "page": job.page,
                "total": job.total,
            ])
            return
        }
        if let error = job.error {
            var answer: [String: Any] = [
                "ok": false,
                "id": job.uploadId,
                "done": true,
                "running": false,
                "error": error,
                "pageCount": job.pageCount,
            ]
            if job.candidates > 0 {
                answer["candidates"] = job.candidates
            }
            send(reply, answer)
            return
        }
        send(reply, [
            "ok": true,
            "id": job.uploadId,
            "done": true,
            "running": false,
            "page": job.page,
            "total": job.total,
        ])
    }

    private func writeUpload(_ request: [String: Any], _ reply: ExactReply) {
        guard let kind = request["kind"] as? String,
              let fileName = request["fileName"] as? String,
              let text = request["text"] as? String
        else {
            reply.fail("upload")
            return
        }
        let uploadId = request["id"] as? String ?? ""
        let textSource = request["textSource"] as? String ?? "DEVICE"
        let found = request["residentNumberFound"] as? String ?? "false"
        let pageCount = request["pageCount"] as? Int ?? 1
        let filePath = request["filePath"] as? String
        if !uploadId.isEmpty && state.sync(execute: { cancelledIds.contains(uploadId) }) {
            send(reply, ["ok": false, "error": "cancelled"])
            return
        }
        state.sync {
            let key = self.jobKey(uploadId)
            guard self.jobs[key]?.uploadId == uploadId else { return }
            self.jobs[key]?.done = true
            self.jobs[key]?.running = false
        }
        context.changed(scanTopic)
        work.async {
            let boundary = "----PushBotBoundary\(UUID().uuidString)"
            let path = "app:/tmp/picked/upload-\(UUID().uuidString).multipart"
            guard let url = self.context.file(path) else {
                self.send(reply, ["ok": false, "error": "write"])
                return
            }
            FileManager.default.createFile(atPath: url.path, contents: nil)
            guard let handle = FileHandle(forWritingAtPath: url.path) else {
                self.send(reply, ["ok": false, "error": "write"])
                return
            }
            var reader: FileHandle?
            do {
                let write = { (text: String) throws in try handle.write(contentsOf: Data(text.utf8)) }
                let field = { (name: String, value: String) throws in
                    try write("--\(boundary)\r\nContent-Disposition: form-data; name=\"\(name)\"\r\n\r\n\(value)\r\n")
                }
                try field("kind", kind)
                try field("fileName", fileName)
                try field("text", text)
                try field("textSource", textSource)
                try field("residentNumberFound", found)
                try field("pageCount", String(pageCount))
                if let filePath {
                    guard let fileURL = self.context.file(filePath) else {
                        throw ScanFailure.read
                    }
                    let safeName = fileName
                        .replacingOccurrences(of: "\"", with: "")
                        .replacingOccurrences(of: "\r", with: "")
                        .replacingOccurrences(of: "\n", with: "")
                    try write("--\(boundary)\r\nContent-Disposition: form-data; name=\"file\"; filename=\"\(safeName)\"\r\nContent-Type: application/pdf\r\n\r\n")
                    let input = try FileHandle(forReadingFrom: fileURL)
                    reader = input
                    while true {
                        let chunk = try input.read(upToCount: 64 * 1024) ?? Data()
                        if chunk.isEmpty {
                            break
                        }
                        try handle.write(contentsOf: chunk)
                    }
                    try? input.close()
                    reader = nil
                    try write("\r\n")
                }
                try write("--\(boundary)--\r\n")
                try handle.close()
                if !uploadId.isEmpty && self.state.sync(execute: { self.cancelledIds.contains(uploadId) }) {
                    try? FileManager.default.removeItem(at: url)
                    self.send(reply, ["ok": false, "error": "cancelled"])
                    return
                }
                _ = self.state.sync {
                    self.temporaryFiles[uploadId, default: []].insert(path)
                }
                self.send(reply, [
                    "ok": true,
                    "path": path,
                    "contentType": "multipart/form-data; boundary=\(boundary)",
                ])
            } catch {
                try? reader?.close()
                try? handle.close()
                try? FileManager.default.removeItem(at: url)
                self.send(reply, ["ok": false, "error": "write"])
            }
        }
    }

    private func deleteTemp(_ request: [String: Any], _ reply: ExactReply) {
        guard let path = request["path"] as? String,
              (path.hasPrefix("app:/tmp/picked/upload-") || path.hasPrefix("app:/tmp/cover-") || path.hasPrefix("app:/tmp/picked/cover-")),
              let url = context.file(path)
        else {
            reply.fail("path")
            return
        }
        state.sync {
            for key in self.temporaryFiles.keys {
                self.temporaryFiles[key]?.remove(path)
            }
        }
        work.async {
            try? FileManager.default.removeItem(at: url)
            self.send(reply, ["ok": true])
        }
    }

    private func takeFiles(for uploadId: String) -> Set<String> {
        temporaryFiles.removeValue(forKey: uploadId) ?? []
    }

    private func deleteFiles(_ paths: Set<String>) {
        work.async {
            for path in paths {
                if let url = self.context.file(path) {
                    try? FileManager.default.removeItem(at: url)
                }
            }
        }
    }

    private func cleanupOldTemporaryFilesOnce() {
        state.async {
            if self.didCleanupOld {
                return
            }
            self.didCleanupOld = true
            self.work.async {
                let cutoff = Date().addingTimeInterval(-86_400)
                for folder in ["app:/tmp", "app:/tmp/picked"] {
                    guard let directory = self.context.file(folder),
                          let files = try? FileManager.default.contentsOfDirectory(
                              at: directory,
                              includingPropertiesForKeys: [.contentModificationDateKey]
                          )
                    else {
                        continue
                    }
                    for url in files {
                        let name = url.lastPathComponent
                        guard name.hasPrefix("upload-") || name.hasPrefix("cover-") else {
                            continue
                        }
                        let values = try? url.resourceValues(forKeys: [.contentModificationDateKey])
                        if let modified = values?.contentModificationDate, modified < cutoff {
                            try? FileManager.default.removeItem(at: url)
                        }
                    }
                }
            }
        }
    }

    private func coverPhoto(_ request: [String: Any], _ reply: ExactReply) {
        guard let path = request["path"] as? String, let url = context.file(path) else {
            reply.fail("path")
            return
        }
        let uploadId = request["id"] as? String ?? ""
        if let indexes = request["cover"] as? [Int] {
            work.async {
                self.writeCoveredPhoto(path: path, uploadId: uploadId, url: url, indexes: indexes, reply: reply)
            }
            return
        }
        if request["firstFrame"] as? Bool == true {
            work.async {
                self.clearPhoto(uploadId)
                guard let source = ScanReaderCore.orientedImage(url: url) else {
                    self.send(reply, ["ok": false, "error": "read"])
                    return
                }
                self.writePhoto(source.image, type: ScanReaderCore.outputType("public.png"), uploadId: uploadId, reply: reply)
            }
            return
        }
        work.async {
            guard let source = ScanReaderCore.orientedImage(url: url) else {
                self.clearPhoto(uploadId)
                self.send(reply, ["ok": false, "error": "read"])
                return
            }
            do {
                var readPieces = try ScanReaderCore.recognizePieces(image: source.image, orientation: .up)
                var drawPieces = readPieces
                var text = ScanReaderCore.orderedText(readPieces)
                if ScanReaderCore.readableCount(text) < minReadableChars {
                    for turns in [1, 2, 3] {
                        guard let rotated = ScanReaderCore.rotated(source.image, quarterTurns: turns) else {
                            continue
                        }
                        let candidate = try ScanReaderCore.recognizePieces(image: rotated, orientation: .up)
                        let candidateText = ScanReaderCore.orderedText(candidate)
                        if ScanReaderCore.readableCount(candidateText) > ScanReaderCore.readableCount(text) {
                            readPieces = candidate
                            drawPieces = candidate.map { piece in
                                RecognizedPiece(
                                    text: piece.text,
                                    box: ScanReaderCore.boxFromRotated(piece.box, quarterTurns: turns)
                                )
                            }
                            text = candidateText
                        }
                    }
                }
                let indexed = drawPieces.enumerated().map { offset, piece in
                    PhotoPiece(index: offset, box: piece.box)
                }
                self.state.sync {
                    if !self.cancelledIds.contains(uploadId) {
                        self.photos[self.jobKey(uploadId)] = (path, indexed)
                    }
                }
                let payload = readPieces.enumerated().map { offset, piece in
                    [
                        "index": offset,
                        "text": piece.text,
                        "box": [piece.box.minX, piece.box.minY, piece.box.width, piece.box.height],
                    ] as [String: Any]
                }
                self.send(reply, [
                    "ok": true,
                    "pieces": payload,
                    "frames": ScanReaderCore.frameCount(url: url),
                    "width": source.image.width,
                    "height": source.image.height,
                ])
            } catch {
                self.clearPhoto(uploadId)
                self.send(reply, ["ok": false, "error": "read"])
            }
        }
    }

    private func clearPhoto(_ uploadId: String) {
        state.sync {
            photos[jobKey(uploadId)] = nil
        }
    }

    private func writeCoveredPhoto(path: String, uploadId: String, url: URL, indexes: [Int], reply: ExactReply) {
        let stored = state.sync { photos.removeValue(forKey: jobKey(uploadId)) }
        let pieces = stored?.pieces ?? []
        let selected = pieces.filter { indexes.contains($0.index) }
        guard stored?.path == path,
              !indexes.isEmpty,
              Set(indexes).count == indexes.count,
              selected.count == indexes.count,
              indexes.allSatisfy({ index in pieces.contains { $0.index == index } })
        else {
            send(reply, ["ok": false, "error": "read"])
            return
        }
        guard let source = ScanReaderCore.orientedImage(url: url) else {
            send(reply, ["ok": false, "error": "read"])
            return
        }
        let width = source.image.width
        let height = source.image.height
        guard let bitmap = CGContext(
            data: nil,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
        ) else {
            send(reply, ["ok": false, "error": "read"])
            return
        }
        bitmap.setFillColor(CGColor(gray: 1, alpha: 1))
        bitmap.fill(CGRect(x: 0, y: 0, width: width, height: height))
        bitmap.draw(source.image, in: CGRect(x: 0, y: 0, width: width, height: height))
        bitmap.setFillColor(CGColor(gray: 0, alpha: 1))
        for piece in selected {
            let box = piece.box
            let boxWidth = box.width * CGFloat(width)
            let boxHeight = box.height * CGFloat(height)
            let drawWidth = boxWidth * 1.15
            let drawHeight = boxHeight * 1.15
            let rect = CGRect(
                x: box.minX * CGFloat(width) - (drawWidth - boxWidth) / 2,
                y: box.minY * CGFloat(height) - (drawHeight - boxHeight) / 2,
                width: drawWidth,
                height: drawHeight
            )
            bitmap.fill(rect)
        }
        guard let output = bitmap.makeImage() else {
            send(reply, ["ok": false, "error": "read"])
            return
        }
        writePhoto(output, type: ScanReaderCore.outputType(source.type), uploadId: uploadId, reply: reply)
    }

    private func writePhoto(_ output: CGImage, type: (uti: String, ext: String), uploadId: String, reply: ExactReply) {
        let outputPath = "app:/tmp/picked/cover-\(UUID().uuidString).\(type.ext)"
        guard let outputURL = context.file(outputPath) else {
            send(reply, ["ok": false, "error": "read"])
            return
        }
        try? FileManager.default.createDirectory(at: outputURL.deletingLastPathComponent(), withIntermediateDirectories: true)
        guard let destination = CGImageDestinationCreateWithURL(outputURL as CFURL, type.uti as CFString, 1, nil) else {
            send(reply, ["ok": false, "error": "read"])
            return
        }
        CGImageDestinationAddImage(destination, output, nil)
        guard CGImageDestinationFinalize(destination) else {
            try? FileManager.default.removeItem(at: outputURL)
            send(reply, ["ok": false, "error": "read"])
            return
        }
        _ = self.state.sync {
            self.temporaryFiles[uploadId, default: []].insert(outputPath)
        }
        send(reply, [
            "ok": true,
            "path": outputPath,
            "type": type.ext == "jpg" ? "jpeg" : "png",
            "width": output.width,
            "height": output.height,
        ])
    }

    private func fileURL(_ request: [String: Any], _ reply: ExactReply) -> URL? {
        guard let path = request["path"] as? String, let url = context.file(path) else {
            reply.fail("path")
            return nil
        }
        return url
    }

    private func failure(_ failure: ScanFailure) -> [String: Any] {
        switch failure {
        case .encrypted:
            return ["ok": false, "error": "encrypted"]
        case .broken:
            return ["ok": false, "error": "broken"]
        case .pageLimit(let pageCount, let candidates):
            return [
                "ok": false,
                "error": "pageLimit",
                "pageCount": pageCount,
                "candidates": candidates,
            ]
        case .tooLarge:
            return ["ok": false, "error": "tooLarge"]
        case .cancelled:
            return ["ok": false, "error": "cancelled"]
        case .read:
            return ["ok": false, "error": "read"]
        }
    }

    private func fits(_ value: [String: Any]) -> Bool {
        guard JSONSerialization.isValidJSONObject(value),
              let data = try? JSONSerialization.data(withJSONObject: value)
        else {
            return false
        }
        return data.count <= maxAnswerBytes
    }

    private func send(_ reply: ExactReply, _ value: [String: Any]) {
        if fits(value) {
            reply.send(value)
        } else {
            reply.send(["ok": false, "error": "tooLarge"])
        }
    }
}