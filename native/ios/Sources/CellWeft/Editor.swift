import SwiftUI
import UIKit

/// Mount a single system editor inside the active grid rectangle. UIKit owns
/// selection, dictation, marked text, paste and the software keyboard.
@MainActor
struct CellEditor: UIViewRepresentable {
    let session: Session
    let region: Region
    let theme: Palette
    let font: CGFloat

    final class Input: UITextField {
        private var opened = false
        override func didMoveToWindow() {
            super.didMoveToWindow()
            if window != nil && !opened {
                opened = true
                DispatchQueue.main.async { [weak self] in
                    guard let self, self.window != nil else { return }
                    self.becomeFirstResponder()
                    self.selectAll(nil)
                }
            }
        }

        override func textRect(forBounds bounds: CGRect) -> CGRect { bounds.insetBy(dx: 5, dy: 0) }
        override func editingRect(forBounds bounds: CGRect) -> CGRect { textRect(forBounds: bounds) }
    }

    @MainActor
    final class Coordinator: NSObject, UITextFieldDelegate {
        let session: Session
        let id: String

        init(_ session: Session, id: String) {
            self.session = session
            self.id = id
        }

        @objc func changed(_ input: UITextField) {
            guard session.page?.nodes.contains(where: { $0.id == id }) == true else { return }
            let text = input.text ?? ""
            let refresh = session.draft != text || session.composing
            session.draft = text
            session.composing = input.markedTextRange != nil
            if id == "search" && refresh && !session.composing {
                session.send("search")
            }
        }

        func textFieldShouldReturn(_ input: UITextField) -> Bool {
            changed(input)
            session.send("key:enter")
            return false
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator(session, id: region.id) }

    func makeUIView(context: Context) -> Input {
        let input = Input()
        input.text = session.draft
        input.delegate = context.coordinator
        input.addTarget(context.coordinator, action: #selector(Coordinator.changed(_:)), for: .editingChanged)
        input.autocorrectionType = .no
        input.autocapitalizationType = .none
        input.returnKeyType = region.id == "search" ? .search : .done
        input.keyboardType = region.role == "number" ? .numbersAndPunctuation : .default
        input.accessibilityIdentifier = region.id
        input.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        return input
    }

    func updateUIView(_ input: Input, context: Context) {
        input.font = UIFont.monospacedSystemFont(ofSize: font, weight: .regular)
        input.textColor = UIColor(Color(rgb: theme.foreground))
        input.backgroundColor = UIColor(Color(rgb: theme.surface))
        input.tintColor = UIColor(Color(rgb: theme.accent))
        input.keyboardAppearance = theme.scheme == .dark ? .dark : .light
        input.accessibilityLabel = region.label
        input.accessibilityHint = region.invalid ? session.page?.notice.text : region.help
        input.layer.borderColor = UIColor(Color(rgb: region.invalid ? theme.error : theme.accent)).cgColor
        input.layer.borderWidth = 1
    }
}

/// UITextView retains native marked text, selection and vertical scrolling.
/// Never replace its text while resizing or acknowledging an animation frame.
@MainActor
struct MultiLineEditor: UIViewRepresentable {
    let session: Session
    let region: Region
    let theme: Palette
    let font: CGFloat

    final class Input: UITextView {
        private var opened = false
        override func didMoveToWindow() {
            super.didMoveToWindow()
            if window != nil && !opened {
                opened = true
                DispatchQueue.main.async { [weak self] in
                    guard let self, self.window != nil else { return }
                    self.becomeFirstResponder()
                    self.selectAll(nil)
                }
            }
        }
    }

    @MainActor
    final class Coordinator: NSObject, UITextViewDelegate {
        let session: Session
        init(_ session: Session) { self.session = session }
        func textViewDidChange(_ input: UITextView) {
            guard session.page?.scope == "edit" else { return }
            session.draft = input.text
            session.composing = input.markedTextRange != nil
        }
        func textViewDidChangeSelection(_ input: UITextView) {
            textViewDidChange(input)
        }
    }
    func makeCoordinator() -> Coordinator { Coordinator(session) }
    func makeUIView(context: Context) -> Input {
        let input = Input()
        input.text = session.draft
        input.delegate = context.coordinator
        input.autocorrectionType = .no
        input.autocapitalizationType = .none
        input.isScrollEnabled = true
        input.accessibilityIdentifier = region.id
        input.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        input.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
        return input
    }
    func updateUIView(_ input: Input, context: Context) {
        input.font = UIFont.monospacedSystemFont(ofSize: font, weight: .regular)
        input.textColor = UIColor(Color(rgb: theme.foreground))
        input.backgroundColor = UIColor(Color(rgb: theme.surface))
        input.tintColor = UIColor(Color(rgb: theme.accent))
        input.keyboardAppearance = theme.scheme == .dark ? .dark : .light
        input.accessibilityLabel = region.label
        input.accessibilityHint = region.invalid ? session.page?.notice.text : region.help
        input.layer.borderColor = UIColor(Color(rgb: region.invalid ? theme.error : theme.accent)).cgColor
        input.layer.borderWidth = 1
    }
}
