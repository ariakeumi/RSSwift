import Foundation

struct ReaderError: LocalizedError, Sendable {
    let message: String
    var errorDescription: String? { message }
}

enum Backend {
    private static let feedIconQueue: OperationQueue = {
        let queue = OperationQueue()
        queue.qualityOfService = .utility
        queue.maxConcurrentOperationCount = 6
        return queue
    }()

    private struct Reply<Value: Decodable>: Decodable {
        let value: Value?
        let error: String?
    }

    struct Acknowledgment: Decodable, Sendable {}

    static func call<Value: Decodable & Sendable>(
        _ operation: String, in source: LibrarySource = .local,
        _ arguments: [String: any Encodable & Sendable] = [:]
    ) async throws -> Value {
        var values = arguments
        values["op"] = operation
        values["source"] = source
        let json = try JSONEncoder().encode(Patch(values: values))
        // A service request can wait on the disk or network. Use a dispatch thread
        // instead of blocking Swift's main actor or its cooperative executor.
        let response = await withCheckedContinuation { continuation in
            let request: @Sendable () -> Void = {
                let result = String(decoding: json, as: UTF8.self).withCString { readers_native_request($0) }
                defer { readers_native_free(result) }
                continuation.resume(returning: Data(bytes: result, count: strlen(result)))
            }
            if operation == "feed_icon" {
                feedIconQueue.addOperation(request)
            } else {
                DispatchQueue.global(qos: .userInitiated).async(execute: request)
            }
        }
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        let reply = try decoder.decode(Reply<Value>.self, from: response)
        if let value = reply.value { return value }
        throw ReaderError(message: reply.error ?? "RSSwift background services are unavailable")
    }

    static func perform(
        _ operation: String, in source: LibrarySource = .local,
        _ arguments: [String: any Encodable & Sendable] = [:]
    ) async throws {
        let _: Acknowledgment = try await call(operation, in: source, arguments)
    }

    static func localized(_ text: String, language: String, isError: Bool = false) -> String {
        let result = language.withCString { language in
            text.withCString { readers_native_localize(language, $0, isError) }
        }
        defer { readers_native_free(result) }
        return String(cString: result)
    }
}
