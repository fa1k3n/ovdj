#pragma once
// OVCP lines as ovcp/src/line.rs reads them: spaces separate parameters, double quotes hold spaces, and inside a
// parameter \" is a quote, \\ a backslash and \n a new line. Commands and keywords are case-insensitive. And what comes back, as one message.

#include <QJsonObject>
#include <QMetaType>
#include <QString>
#include <QStringList>

namespace OvcpLine {

/// The parameters of a line; `ok` is false when a quote is left open (the parameters so far are returned).
QStringList split(const QString &line, bool *ok = nullptr);
/// A parameter quoted when it needs it, so that split() reads it back.
QString quote(const QString &param);
/// The line as it may be read: without a token, a password and a PIN, however they are written. Also for a line that Engine quotes back.
QString shown(const QString &line);
/// A REQ id: 1 to 32 letters, digits, '-' or '_'.
bool validReq(const QString &id);
/// What a refusal says after its code, its command and ERROR or FAILED; empty when it says no more.
QString refusalReason(const QString &head);

} // namespace OvcpLine

/// One message from the server: a reply (with its REQ id when tagged) or an event.
struct OvcpMessage {
    enum Kind { Reply, Event, Stray };
    Kind kind = Stray;
    /// The REQ id of a tagged reply (`RES <id> …`), else empty.
    QString req;
    /// 101, 200, 201, 202, 4xx, 5xx; 0 for a line that is not a reply or an event.
    int code = 0;
    /// The first line without `RES <id>`, such as `201 PING OK` or `101 PLAY`.
    QString head;
    /// The event's name, or the command's in a reply (`PING`); empty for `400 ERROR`.
    QString name;
    /// The lines after the head: the JSON of an event, the one line of a 201, a 200's lines (without the empty end).
    QStringList body;
    /// Why it was refused, as the server's message ID (RP-147); empty from a server that gives words only.
    QString refusal;
    /// The reply to a keepalive PING (the terminal hides those by default).
    bool keepalive = false;

    bool ok() const { return code >= 100 && code < 300; }
    /// The first body line as a JSON object (an event, most 201 replies).
    QJsonObject json() const;
};

Q_DECLARE_METATYPE(OvcpMessage)
