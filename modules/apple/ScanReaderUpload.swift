import Foundation

func multipartField(_ boundary: String, _ name: String, _ value: String) -> String {
    "--\(boundary)\r\nContent-Disposition: form-data; name=\"\(name)\"\r\n\r\n\(value)\r\n"
}

func uploadFields(_ boundary: String, kind: String, fileName: String, text: String, request: [String: Any]) -> String {
    var fields = [
        ("kind", kind),
        ("fileName", fileName),
        ("text", text),
        ("textSource", request["textSource"] as? String ?? "DEVICE"),
        ("residentNumberFound", request["residentNumberFound"] as? String ?? "false"),
    ]
    fields += (request["maskedKinds"] as? [String] ?? []).map { ("maskedKinds", $0) }
    fields.append(("pageCount", String(request["pageCount"] as? Int ?? 1)))
    return fields.map { multipartField(boundary, $0.0, $0.1) }.joined()
}
