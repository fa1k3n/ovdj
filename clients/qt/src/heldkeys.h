#pragma once
#include <QObject>

/// A key held down is one press (DC-24, #885). The system repeats it up to 30 times a second, and each repeat would be a press: F1
/// would start the goal song, stop it, start the next… So the repeats of the keys that press something (F1 to F8, Space, Return,
/// Esc) reach no window of the program, nor those of F9 to F12. The arrows and the letters repeat, and so does all that is typed in a field.
class HeldKeys : public QObject {
    Q_OBJECT
public:
    using QObject::QObject;
    /// Is this repeat of `key` to be dropped, with the focus on `focus`?
    static bool drops(int key, const QObject *focus);

protected:
    bool eventFilter(QObject *to, QEvent *e) override;
};
