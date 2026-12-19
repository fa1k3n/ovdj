#pragma once
// Small things the views need, kept in C++ so they can be unit tested.

#include <QColor>
#include <QObject>
#include <QVariant>

class Util : public QObject {
    Q_OBJECT
    /// The last address openUrl was given (for tests).
    Q_PROPERTY(QString lastOpened READ lastOpened NOTIFY opened)
public:
    using QObject::QObject;

    /// Open a web page in the browser; with browser false (tests) only remember it.
    Q_INVOKABLE void openUrl(const QString &url);
    QString lastOpened() const { return m_lastOpened; }
    bool browser = true;

    /// 75.4 → "1:15"
    Q_INVOKABLE static QString fmt(double secs);
    /// 75.4 → "1:15.4"
    Q_INVOKABLE static QString fmt1(double secs);
    /// Seconds since 1970 → a short local date and time.
    Q_INVOKABLE static QString when(qint64 secs);
    /// Where a track stops: its start plus its play length, or its end.
    Q_INVOKABLE static double trackEnd(const QVariantMap &track);
    /// "p" playing, "x" played, "n" next, "w" waiting.
    Q_INVOKABLE static QString trackState(const QVariantMap &slot, int i, const QVariant &now);
    Q_INVOKABLE static int playedCount(const QVariantMap &slot);
    /// The photo of a slot: its team for goal slots, otherwise by its icon; "" for none.
    Q_INVOKABLE static QString photoFor(const QVariantMap &slot);
    Q_INVOKABLE static QString coverUrl(const QString &title, bool played);
    Q_INVOKABLE static QString photoUrl(const QString &photo, const QColor &tint);
    /// The tokens of a skin from skins.json (lcars when unknown).
    Q_INVOKABLE static QVariantMap skin(const QString &name);
    /// WCAG contrast ratio of two colours.
    Q_INVOKABLE static double contrast(const QColor &a, const QColor &b);

signals:
    void opened();

private:
    QString m_lastOpened;
};
