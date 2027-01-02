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

namespace {

/// The same line with its words in letters alone written without quotes and backslashes, and without a quote that is left open: Engine reads
/// `"PAIR" 1` as `PAIR 1`.
QString bare(QString line) {
    bool closed = true;
    split(line, &closed);
    if (!closed) {
        qsizetype last = -1;
        for (qsizetype i = 0; i < line.size(); ++i)
            if (line[i] == '\\')
                ++i;
            else if (line[i] == '"')
                last = i;
        line.remove(last, 1);
    }
    static const QRegularExpression param(R"re((?:"(?:[^"\\]|\\.)*"|\\.|[^\s"\\])+)re"), letters("^[A-Za-z]+$");
    QString out;
    qsizetype at = 0;
    for (auto it = param.globalMatch(line); it.hasNext();) {
        const auto m = it.next();
        const QString is = split(m.captured()).value(0);
        out += line.mid(at, m.capturedStart() - at) + (letters.match(is).hasMatch() ? is : m.captured());
        at = m.capturedEnd();
    }
    return out + line.mid(at);
}

/// Empty when nothing in it is to be hidden.
QString hidden(const QString &line) {
    static const QString param = R"re((?:"(?:[^"\\]|\\.)*"|\\.|[^\s"\\])+)re", tag = "^(\\s*(?:REQ\\s+" + param + "\\s+)*",
                         name = R"re((?:"(?:[^"\\]|\\.)*"|[^\s"]+))re";
    static const QRegularExpression secret(tag + "(?:HELLO\\s.*\\sTOKEN\\s+|PAIR\\s+PASSWORD\\s+|USER\\s+(?:ADD|PASSWORD)\\s+|PASSWORD\\s+(?!NONE\\s*$)|"
                                                 "NETWORK\\s+(?:OWN|JOIN)\\s+" + name + "\\s+(?!COUNTRY\\s+\\S+\\s*$)|"
                                                 // a name that cannot be read, as with its closing quote missing: all of it
                                                 "NETWORK\\s+(?:OWN|JOIN)\\s+(?!" + name + "(?:\\s|$))))\\S.*$", QRegularExpression::CaseInsensitiveOption);
    // a PIN, or a link's code: with its REQ it is as good as the token for a minute
    static const QRegularExpression pin(tag + "PAIR\\s+)(?!(?:ROLE|LINK|PASSWORD)(?:\\s|$))" + param + "(?:\\s+[0-9]+(?=\\s|$))*", QRegularExpression::CaseInsensitiveOption);
    if (const auto m = secret.match(line); m.hasMatch())
        return m.captured(1) + "…";
    if (const auto m = pin.match(line); m.hasMatch())
        return m.captured(1) + "…" + line.mid(m.capturedEnd());
    return {};
}

} // namespace

QString shown(const QString &line) {
    if (const QString h = hidden(line); !h.isEmpty())
        return h;
    const QString h = hidden(bare(line));
    return h.isEmpty() ? line : h;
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
