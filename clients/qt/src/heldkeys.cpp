#include "heldkeys.h"

#include <QGuiApplication>
#include <QKeyEvent>
#include <QMetaObject>

bool HeldKeys::drops(int key, const QObject *focus) {
    // a field, or lines of text
    const auto has = [focus](const char *property) { return focus && focus->metaObject()->indexOfProperty(property) >= 0; };
    if (key == Qt::Key_Space)
        return !has("cursorPosition");
    if (key == Qt::Key_Return || key == Qt::Key_Enter)
        return !has("textDocument");
    return key == Qt::Key_Escape || (key >= Qt::Key_F1 && key <= Qt::Key_F12);
}

bool HeldKeys::eventFilter(QObject *to, QEvent *e) {
    if (e->type() != QEvent::KeyPress && e->type() != QEvent::KeyRelease)
        return QObject::eventFilter(to, e);
    const auto *k = static_cast<QKeyEvent *>(e);
    if (!k->isAutoRepeat() || !drops(k->key(), QGuiApplication::focusObject()))
        return QObject::eventFilter(to, e);
    e->accept();
    return true;
}
