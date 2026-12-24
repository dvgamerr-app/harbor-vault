// The AutoFill extension that macOS starts when a website asks for a passkey. It only passes the
// request to the application, which asks the user and holds the keys.
// The messages match src/passkey_provider/macos.rs.
import AuthenticationServices
import LocalAuthentication

private struct Ask: Encodable {
    var create: Bool
    var site: String
    var user = Data()
    var account = ""
    var clientHash: Data
    var credentials: [Data]
}

private struct Answer: Decodable {
    var status: String
    var account: String?
    var credential: Data?
    var attestation: Data?
    var data: Data?
    var signature: Data?
    var user: Data?
}

/// A connection to the application. Everything except `cancel` blocks.
private final class Connection {
    private let descriptor: Int32
    private let lock = NSLock()
    private var cancelled = false

    init?(path: String) {
        descriptor = socket(AF_UNIX, SOCK_STREAM, 0)
        guard descriptor >= 0 else { return nil }
        var on: Int32 = 1
        setsockopt(descriptor, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        let bytes = Array(path.utf8)
        // The rest of the field stays zero, which ends the path.
        guard bytes.count < MemoryLayout.size(ofValue: address.sun_path) else { return nil }
        withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: bytes) }
        let result = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(descriptor, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard result == 0 else { return nil }
    }

    // Also runs when the initializer fails, once every property is set.
    deinit {
        if descriptor >= 0 { close(descriptor) }
    }

    /// Ends the request in the application, and any call that waits for its answer.
    func cancel() {
        lock.lock()
        defer { lock.unlock() }
        cancelled = true
        shutdown(descriptor, SHUT_RDWR)
    }

    var isCancelled: Bool {
        lock.lock()
        defer { lock.unlock() }
        return cancelled
    }

    func send(_ payload: Data) -> Bool {
        var frame = withUnsafeBytes(of: UInt32(payload.count)) { Data($0) }
        frame.append(payload)
        return frame.withUnsafeBytes { buffer in
            var sent = 0
            while sent < buffer.count {
                let count = write(descriptor, buffer.baseAddress! + sent, buffer.count - sent)
                if count < 0 && errno == EINTR { continue }
                guard count > 0 else { return false }
                sent += count
            }
            return true
        }
    }

    func receive() -> Answer? {
        guard let header = read(count: 4) else { return nil }
        let length = header.withUnsafeBytes { $0.loadUnaligned(as: UInt32.self) }
        guard length > 0, length <= 1 << 20, let payload = read(count: Int(length)) else {
            return nil
        }
        return try? JSONDecoder().decode(Answer.self, from: payload)
    }

    private func read(count: Int) -> Data? {
        var data = Data(count: count)
        let complete = data.withUnsafeMutableBytes { buffer in
            var received = 0
            while received < count {
                let part = Darwin.read(
                    descriptor, buffer.baseAddress! + received, count - received)
                if part < 0 && errno == EINTR { continue }
                guard part > 0 else { return false }
                received += part
            }
            return true
        }
        return complete ? data : nil
    }
}

@objc(CredentialProviderViewController)
final class CredentialProviderViewController: ASCredentialProviderViewController {
    private var connection: Connection?
    /// False once macOS closed the window or the request was answered.
    private var active = true

    override func loadView() {
        let label = NSTextField(wrappingLabelWithString: "Continue in Harbor Vault.")
        label.alignment = .center
        label.translatesAutoresizingMaskIntoConstraints = false
        view = NSView(frame: NSRect(x: 0, y: 0, width: 360, height: 100))
        view.addSubview(label)
        NSLayoutConstraint.activate([
            label.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            label.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 20),
            label.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -20),
        ])
    }

    override func viewWillDisappear() {
        super.viewWillDisappear()
        active = false
        connection?.cancel()
        connection = nil
    }

    // Every request needs the user, so macOS has to show this window.
    override func provideCredentialWithoutUserInteraction(
        for credentialRequest: any ASCredentialRequest
    ) {
        fail(credentialRequest is ASPasskeyCredentialRequest ? .userInteractionRequired : .failed)
    }

    /// Signs in with the passkey that the user chose in the list of macOS.
    override func prepareInterfaceToProvideCredential(
        for credentialRequest: any ASCredentialRequest
    ) {
        guard let request = credentialRequest as? ASPasskeyCredentialRequest,
            let identity = request.credentialIdentity as? ASPasskeyCredentialIdentity
        else { return fail(.failed) }
        ask(
            Ask(
                create: false, site: identity.relyingPartyIdentifier,
                clientHash: request.clientDataHash, credentials: [identity.credentialID]))
    }

    /// Signs in with a passkey that the user chooses in the application.
    override func prepareCredentialList(
        for serviceIdentifiers: [ASCredentialServiceIdentifier],
        requestParameters: ASPasskeyCredentialRequestParameters
    ) {
        ask(
            Ask(
                create: false, site: requestParameters.relyingPartyIdentifier,
                clientHash: requestParameters.clientDataHash,
                credentials: requestParameters.allowedCredentials))
    }

    // The application fills no passwords here.
    override func prepareCredentialList(for serviceIdentifiers: [ASCredentialServiceIdentifier]) {
        fail(.failed)
    }

    override func prepareInterface(forPasskeyRegistration registrationRequest: any ASCredentialRequest)
    {
        guard let request = registrationRequest as? ASPasskeyCredentialRequest,
            let identity = request.credentialIdentity as? ASPasskeyCredentialIdentity,
            request.supportedAlgorithms.contains(.ES256)
        else { return fail(.failed) }
        var excluded: [Data] = []
        if #available(macOS 15.0, *) {
            excluded = request.excludedCredentials?.map(\.credentialID) ?? []
        }
        ask(
            Ask(
                create: true, site: identity.relyingPartyIdentifier, user: identity.userHandle,
                account: identity.userName, clientHash: request.clientDataHash,
                credentials: excluded))
    }

    private func ask(_ question: Ask) {
        guard let payload = try? JSONEncoder().encode(question),
            let group = Bundle.main.object(forInfoDictionaryKey: "HarborVaultGroup") as? String,
            let folder = FileManager.default.containerURL(
                forSecurityApplicationGroupIdentifier: group)
        else { return fail(.failed) }
        let path = folder.appendingPathComponent("passkey").path
        startApplication()
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            // An application that was closed needs a moment before it listens.
            for _ in 0..<60 {
                if let connection = Connection(path: path) {
                    self?.run(connection, question, payload)
                    return
                }
                Thread.sleep(forTimeInterval: 0.5)
                guard self != nil else { return }
            }
            DispatchQueue.main.async { self?.fail(.failed) }
        }
    }

    /// Opens the application that contains this extension, unless it is already open.
    private func startApplication() {
        // <application>.app/Contents/PlugIns/<extension>.appex
        var application = Bundle.main.bundleURL
        for _ in 0..<3 { application.deleteLastPathComponent() }
        application.resolveSymlinksInPath()
        let running = NSWorkspace.shared.runningApplications.contains {
            $0.bundleURL?.resolvingSymlinksInPath() == application
        }
        if !running {
            // Without it, connecting fails and ends the request.
            NSWorkspace.shared.openApplication(
                at: application, configuration: NSWorkspace.OpenConfiguration())
        }
    }

    /// Runs outside the main thread until the application answers.
    private nonisolated func run(_ connection: Connection, _ question: Ask, _ payload: Data) {
        let started = DispatchQueue.main.sync {
            MainActor.assumeIsolated {
                if self.active { self.connection = connection }
                return self.active
            }
        }
        guard started, connection.send(payload) else {
            DispatchQueue.main.async { self.fail(.failed) }
            return
        }
        var answer = connection.receive()
        if let request = answer, request.status == "verify" {
            // Closing the connection declines the request in the application.
            guard confirm(request.account ?? question.site, question.site),
                connection.send(Data("true".utf8))
            else {
                connection.cancel()
                DispatchQueue.main.async { self.fail(.userCanceled) }
                return
            }
            answer = connection.receive()
        }
        DispatchQueue.main.async { self.finish(question, answer) }
    }

    /// Has the user confirm with Touch ID or the password of the Mac.
    private nonisolated func confirm(_ account: String, _ site: String) -> Bool {
        let done = DispatchSemaphore(value: 0)
        var confirmed = false
        LAContext().evaluatePolicy(
            .deviceOwnerAuthentication, localizedReason: "use the passkey of \(account) on \(site)"
        ) { success, _ in
            confirmed = success
            done.signal()
        }
        done.wait()
        return confirmed
    }

    private func finish(_ question: Ask, _ answer: Answer?) {
        guard active else { return }
        switch answer?.status {
        case "done":
            guard let answer, let credential = answer.credential else { return fail(.failed) }
            if question.create, let attestation = answer.attestation {
                active = false
                extensionContext.completeRegistrationRequest(
                    using: ASPasskeyRegistrationCredential(
                        relyingParty: question.site, clientDataHash: question.clientHash,
                        credentialID: credential, attestationObject: attestation),
                    completionHandler: nil)
            } else if !question.create, let data = answer.data, let signature = answer.signature {
                active = false
                extensionContext.completeAssertionRequest(
                    using: ASPasskeyAssertionCredential(
                        userHandle: answer.user ?? Data(), relyingParty: question.site,
                        signature: signature, clientDataHash: question.clientHash,
                        authenticatorData: data, credentialID: credential),
                    completionHandler: nil)
            } else {
                fail(.failed)
            }
        case "declined":
            fail(.userCanceled)
        case "notFound":
            fail(.credentialIdentityNotFound)
        case "excluded":
            if #available(macOS 15.0, *) {
                fail(.matchedExcludedCredential)
            } else {
                fail(.failed)
            }
        default:
            fail(.failed)
        }
    }

    private func fail(_ code: ASExtensionError.Code) {
        guard active else { return }
        active = false
        extensionContext.cancelRequest(withError: ASExtensionError(code))
    }
}
