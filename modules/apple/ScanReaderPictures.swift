import CoreGraphics
import CoreImage
import Foundation
import ImageIO
import PDFKit
import Vision

extension ScanReaderCore {
    static func joinedLines(_ text: String, _ more: String) -> String {
        var lines = text.split(separator: "\n").map(String.init)
        var seen = text.split(separator: "\n").map { $0.filter { !$0.isWhitespace } }.joined(separator: "\n")
        for line in more.split(separator: "\n").map(String.init) {
            let whole = line.filter { !$0.isWhitespace }
            let reordered = line.filter(\.isNumber).count < 6
                && line.split(whereSeparator: \.isWhitespace).allSatisfy { seen.contains($0) }
            if seen.contains(whole) || reordered {
                continue
            }
            lines.append(line)
            seen += "\n" + whole
        }
        return lines.joined(separator: "\n")
    }

    static func properties(url: URL) -> String {
        let values = PDFDocument(url: url)?.documentAttributes?.values.map { $0 } ?? []
        return values.flatMap { value -> [String] in
            if let text = value as? String { return [text] }
            return value as? [String] ?? []
        }
        .sorted()
        .joined(separator: "\n")
    }

    static func hasAttachments(url: URL) -> Bool {
        guard let document = PDFDocument(url: url) else { return true }
        for index in 0..<document.pageCount {
            if document.page(at: index)?.annotations.contains(where: { $0.type == "FileAttachment" }) == true {
                return true
            }
        }
        guard let catalog = document.documentRef?.catalog else { return true }
        var names: CGPDFDictionaryRef?
        var files: CGPDFDictionaryRef?
        guard CGPDFDictionaryGetDictionary(catalog, "Names", &names), let names else { return false }
        return CGPDFDictionaryGetDictionary(names, "EmbeddedFiles", &files)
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
}
