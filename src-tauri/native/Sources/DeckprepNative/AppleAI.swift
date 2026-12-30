// Apple Intelligence on this Mac, through the Foundation Models framework (macOS 26+).
// It runs on the device: file names never leave the computer.
import Foundation
#if canImport(FoundationModels)
import FoundationModels
#endif

public typealias DPReply = @convention(c) (UInt64, Bool, UnsafePointer<CChar>) -> Void

/// Whether Apple Intelligence can answer right now; else why not, in a sentence.
@_cdecl("dp_apple_ai_status")
public func dpAppleAIStatus() -> UnsafeMutablePointer<CChar> {
    strdup(appleAIStatus())
}

func appleAIStatus() -> String {
    #if canImport(FoundationModels)
    if #available(macOS 26.0, *) {
        switch SystemLanguageModel.default.availability {
        case .available: return ""
        case .unavailable(.deviceNotEligible): return "This Mac can’t run Apple Intelligence."
        case .unavailable(.appleIntelligenceNotEnabled): return "Turn on Apple Intelligence in System Settings."
        case .unavailable(.modelNotReady): return "Apple Intelligence is still downloading. Try again later."
        default: return "Apple Intelligence isn’t available right now."
        }
    }
    #endif
    return "Needs macOS 26 or later."
}

/// Sends one prompt to the on-device model; `reply(token, ok, text)` is called once, on any thread.
@_cdecl("dp_apple_ai_ask")
public func dpAppleAIAsk(_ prompt: UnsafePointer<CChar>, _ token: UInt64, _ reply: DPReply) {
    let text = String(cString: prompt)
    let done: (Bool, String) -> Void = { ok, s in s.withCString { reply(token, ok, $0) } }
    #if canImport(FoundationModels)
    if #available(macOS 26.0, *) {
        let status = appleAIStatus()
        guard status.isEmpty else { return done(false, status) }
        Task.detached {
            do {
                let session = LanguageModelSession(instructions: "You tidy the tags of DJ music files. Answer with JSON only.")
                let r = try await session.respond(to: text)
                done(true, r.content)
            } catch {
                done(false, error.localizedDescription)
            }
        }
        return
    }
    #endif
    done(false, "Needs macOS 26 or later.")
}
