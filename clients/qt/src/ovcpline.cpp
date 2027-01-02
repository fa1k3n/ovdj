#include "ovcpline.h"

#include <QJsonDocument>
#include <QRegularExpression>

namespace OvcpLine {

QStringList split(const QString &line, bool *ok) {
    QStringList out;
    QString cur;
    bool quoted = false, have = false;
    for (qsizetype i = 0; i < line.size(); ++i) {
        const QChar c = line[i];
        if (c == '\\') {
            if (i + 1 < line.size()) {
                const QChar x = line[++i];
                cur += x == 'n' ? QChar('\n') : x;
            } else {
                cur += '\\';
            }
            have = true;
        } else if (c == '"') {
            quoted = !quoted;
            have = true;
        } else if (c.isSpace() && !quoted) {
            if (have) {
                out << cur;
                cur.clear();
                have = false;
            }
        } else {
            cur += c;
            have = true;
        }
    }
    if (have)
        out << cur;
    if (ok)
        *ok = !quoted;
    return out;
}

QString quote(const QString &p) {
    bool plain = !p.isEmpty();
    for (const QChar c : p)
        if (c.isSpace() || c == '"' || c == '\\')
            plain = false;
    if (plain)
        return p;
    QString s = "\"";
    for (const QChar c : p) {
        if (c == '"')
            s += "\\\"";
        else if (c == '\\')
            s += "\\\\";
        else if (c == '\n')
            s += "\\n";
        else
            s += c;
    }
    return s + '"';
}

bool validReq(const QString &id) {
    if (id.isEmpty() || id.size() > 32)
        return false;
    for (const QChar c : id)
        if (!(c.isDigit() && c.unicode() < 128) && !((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')) && c != '-' && c != '_')
            return false;
    return true;
}

QString refusalReason(const QString &head) {
    static const QRegularExpression before("^(\\d+ )?(\\S+ (ERROR|FAILED) ?)?");
    return QString(head).remove(before);
}

} // namespace OvcpLine

QJsonObject OvcpMessage::json() const {
    return body.isEmpty() ? QJsonObject() : QJsonDocument::fromJson(body.first().toUtf8()).object();
}
