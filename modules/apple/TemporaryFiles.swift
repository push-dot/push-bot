import Foundation

private let temporaryFolder = "app:/tmp/"
private let pickedFolder = "app:/tmp/picked/"
private let writtenPrefixes = ["upload-", "cover-"]

private func isOneName(_ name: Substring) -> Bool {
    !name.isEmpty && !name.contains("/") && !name.contains("..") && name != "."
}

func temporaryPathMayBeDeleted(_ path: String) -> Bool {
    if path.hasPrefix(pickedFolder) {
        return isOneName(path.dropFirst(pickedFolder.count))
    }
    guard path.hasPrefix(temporaryFolder + "cover-") else { return false }
    return isOneName(path.dropFirst(temporaryFolder.count))
}

/// `date` is when the file came into the folder. Without one the file still
/// goes: it was listed at launch, before anything could be picked.
func temporaryFileIsStale(folder: String, name: String, date: Date?, now: Date) -> Bool {
    guard folder + "/" == pickedFolder || writtenPrefixes.contains(where: name.hasPrefix) else { return false }
    guard let date else { return true }
    return date < now.addingTimeInterval(-86_400)
}

/// Once per process. The folders are listed before this returns, so a file
/// picked afterwards is never on the list; the dates are read and the files
/// removed in the background.
enum TemporaryFileCleanup {
    nonisolated(unsafe) private static var started = false

    static func start(resolve: (String) -> URL?) {
        guard !started else { return }
        started = true
        let listed: [(folder: String, url: URL)] = ["app:/tmp", "app:/tmp/picked"].flatMap { folder -> [(String, URL)] in
            guard let directory = resolve(folder),
                  let files = try? FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
            else { return [] }
            return files.map { (folder, $0) }
        }
        DispatchQueue.global(qos: .utility).async {
            let now = Date()
            for (folder, url) in listed {
                let values = try? url.resourceValues(forKeys: [.isRegularFileKey, .addedToDirectoryDateKey, .creationDateKey])
                guard values?.isRegularFile == true,
                      temporaryFileIsStale(folder: folder, name: url.lastPathComponent,
                                           date: values?.addedToDirectoryDate ?? values?.creationDate, now: now)
                else { continue }
                try? FileManager.default.removeItem(at: url)
            }
        }
    }
}
