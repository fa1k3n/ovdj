#include "language.h"

#include "words.h"

#include <QCoreApplication>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QLocale>
#include <QRegularExpression>

static QJsonObject engineTexts; // empty in English: the server's own words are that

QString Language::of(const QString &choice, const QStringList &computer) {
    if (all().contains(choice))
        return choice;
    for (const QString &c : computer)
        if (const QString l = c.section(QRegularExpression("[-_]"), 0, 0).toLower(); all().contains(l))
            return l;
    return "en";
}

bool Language::use(const QString &choice) {
    const QLocale computer = QLocale::system();
    m_now = of(choice, computer.uiLanguages());
    QCoreApplication::removeTranslator(&m_texts);
    const bool ok = m_now == "en" || (m_texts.load(":/i18n/ovdj_" + m_now + ".qm") && QCoreApplication::installTranslator(&m_texts));
    if (!ok)
        m_now = "en";
    QFile f(":/lang/engine." + m_now + ".json");
    engineTexts = m_now != "en" && f.open(QIODevice::ReadOnly) ? QJsonDocument::fromJson(f.readAll()).object() : QJsonObject();
    QLocale::setDefault(computer.name().startsWith(m_now + '_') ? computer : QLocale(m_now));
    emit changed();
    return ok;
}

QString Language::text(const QJsonObject &message) {
    const QString words = engineTexts.value(message.value("id").toString()).toString();
    if (words.isEmpty())
        return message.value("text").toString();
    const QJsonObject values = message.value("values").toObject();
    static const QRegularExpression place("\\{(\\w+)\\}");
    QString out;
    qsizetype at = 0;
    for (auto i = place.globalMatch(words); i.hasNext();) {
        const auto m = i.next();
        const QJsonValue v = values.value(m.captured(1));
        const QString said = v.isObject() ? text(v.toObject()) : v.toVariant().toString();
        out += words.mid(at, m.capturedStart() - at) + (m.captured(1) == "bus" ? Words::bus(said) : said);
        at = m.capturedEnd();
    }
    return out + words.mid(at);
}

QJsonObject Language::told(QJsonObject body) {
    if (engineTexts.isEmpty())
        return body;
    const auto say = [&body](const QString &key, const QString &id, const QString &values) {
        if (body.value(id).isString() && body.value(values).isObject())
            body[key] = text({{"id", body.value(id)}, {"values", body.value(values)}, {"text", body.value(key)}});
    };
    for (const QString &k : body.keys()) {
        const QJsonValue v = body.value(k);
        if (k == "message")
            say(k, "id", "values");
        else if (k.endsWith("_id"))
            say(k.chopped(3), k, k.chopped(3) + "_values");
        else if (v.isObject() && !k.endsWith("values"))
            body[k] = told(v.toObject());
        else if (v.isArray() && !v.toArray().isEmpty() && v.toArray().first().isObject()) {
            QJsonArray a = v.toArray();
            for (qsizetype i = 0; i < a.size(); ++i)
                a[i] = told(a[i].toObject());
            body[k] = a;
        }
    }
    return body;
}
