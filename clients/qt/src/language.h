#pragma once
#include <QJsonObject>
#include <QObject>
#include <QStringList>
#include <QTranslator>

/// The language of the texts (DC-110): the computer's, or the one chosen in Setup › Look. English is the text in the
/// code; the others are in i18n/, built in. Dates and week days follow it, as Qt's default locale.
class Language : public QObject {
    Q_OBJECT
public:
    using QObject::QObject;
    static QStringList all() { return {"en", "sv"}; }
    /// The language for a choice: empty is the computer's, and English when there are no texts in that.
    static QString of(const QString &choice, const QStringList &computer);
    /// False when the texts are not built in (then English).
    bool use(const QString &choice);
    QString now() const { return m_now; }

    /// What the server told (#259): each text of the engine's in `body` (`message` with `id` and `values`, or `error` with
    /// `error_id` and `error_values`, …) in the language used now. A message it does not know stays in the server's words.
    static QJsonObject told(QJsonObject body);
    /// One message: `{"id":…,"values":{…},"text":…}`.
    static QString text(const QJsonObject &message);

signals:
    void changed();

private:
    QTranslator m_texts;
    QString m_now = "en";
};
