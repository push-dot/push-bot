import CoreGraphics
import CoreImage
import Foundation
import ImageIO
import PDFKit
import Vision

private let scanTopic = "scan.progress"
private let maxAnswerBytes = 1024 * 1024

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
                let candidates = info.pages.filter { $0.chars < minReadableChars || $0.picture }.count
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
                    if candidates == 0 || info.pages.filter({ $0.chars < minReadableChars }).count > maxScanPages || candidates > maxVisionPages {
                        self.jobs[key]?.done = true
                        self.jobs[key]?.running = false
                    }
                }
                self.context.changed(scanTopic)
                var result: [String: Any] = ["ok": true, "pageCount": info.pageCount, "pages": pages]
                if includeTexts {
                    result["properties"] = ScanReaderCore.properties(url: url)
                    result["attachments"] = ScanReaderCore.hasAttachments(url: url)
                }
                self.send(reply, result)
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
                        self.jobs[key]?.candidates = scanned.pages.filter { $0.chars < minReadableChars || $0.picture }.count
                        self.jobs[key]?.running = false
                        self.jobs[key]?.done = true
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
              let fileName = request["fileName"] as? String
        else {
            reply.fail("upload")
            return
        }
        let text = request["text"] as? String
        let uploadId = request["id"] as? String ?? ""
        let filePath = request["filePath"] as? String
        let read = text?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty == false
        if !read && filePath == nil {
            reply.fail("upload")
            return
        }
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
                try write(uploadFields(boundary, kind: kind, fileName: fileName, text: text, request: request))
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
              temporaryPathMayBeDeleted(path),
              let url = context.file(path),
              (try? url.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile != false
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