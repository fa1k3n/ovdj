#pragma once
// OVCP lines as ovcp/src/line.rs reads them: spaces separate parameters, double quotes hold spaces, and inside a
// parameter \" is a quote, \\ a backslash and \n a new line. Commands and keywords are case-insensitive.

#include <QString>
#include <QStringList>

namespace OvcpLine {

/// The parameters of a line; `ok` is false when a quote is left open (the parameters so far are returned).
QStringList split(const QString &line, bool *ok = nullptr);
/// A parameter quoted when it needs it, so that split() reads it back.
QString quote(const QString &param);
/// A REQ id: 1 to 32 letters, digits, '-' or '_'.
bool validReq(const QString &id);

} // namespace OvcpLine
