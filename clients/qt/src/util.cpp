#include "util.h"

#include <QDateTime>
#include <QDesktopServices>
#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QUrl>
#include <cmath>

void Util::openUrl(const QString &url) {
    m_lastOpened = url;
    emit opened();
    if (browser)
        QDesktopServices::openUrl(QUrl(url));
}

QString Util::fmt(double secs) {
    const qint64 s = qMax<qint64>(0, std::llround(secs));
    return QString("%1:%2").arg(s / 60).arg(s % 60, 2, 10, QChar('0'));
}

QString Util::fmt1(double secs) {
    secs = qMax(0.0, std::round(secs * 10) / 10);
    const qint64 m = qint64(secs) / 60;
    return QString("%1:%2").arg(m).arg(secs - m * 60, 4, 'f', 1, QChar('0'));
}

QString Util::when(qint64 secs) {
    return QLocale().toString(QDateTime::fromSecsSinceEpoch(secs), QLocale::ShortFormat);
}

double Util::trackEnd(const QVariantMap &t) {
    const double dur = t.value("dur").toDouble(), len = t.value("len").toDouble();
    return len > 0 ? qMin(dur, t.value("start").toDouble() + len) : dur;
}

QString Util::trackState(const QVariantMap &slot, int i, const QVariant &now) {
    const QVariantMap n = now.toMap();
    if (!n.isEmpty() && n.value("kind") == "slot" && n.value("id") == slot.value("id") && n.value("i").toInt() == i && !n.value("preview").toBool())
        return "p";
    const QVariantList tracks = slot.value("tracks").toList();
    if (i >= 0 && i < tracks.size() && tracks.at(i).toMap().value("st") == "x")
        return "x";
    const QVariant next = slot.value("next");
    if (next.isValid() && !next.isNull() && next.toInt() == i)
        return "n";
    return "w";
}

int Util::playedCount(const QVariantMap &slot) {
    int n = 0;
    for (const QVariant &t : slot.value("tracks").toList())
        n += t.toMap().value("st") == "x";
    return n;
}

QString Util::photoFor(const QVariantMap &slot) {
    const QString team = slot.value("team").toString();
    if (team == "home" || team == "away")
        return team;
    static const QHash<QString, QString> byIcon{{"puck", "pause"}, {"box", "pen"}, {"pp", "pp"}, {"zamboni", "int"}};
    return byIcon.value(slot.value("ic").toString());
}

QString Util::coverUrl(const QString &title, bool played) {
    return "image://cover/" + QString::fromUtf8(QUrl::toPercentEncoding(title)) + (played ? "?played" : "");
}

QString Util::photoUrl(const QString &photo, const QColor &tint) {
    return photo.isEmpty() ? QString() : "image://photo/" + photo + "/" + tint.name().mid(1);
}

QVariantMap Util::skin(const QString &name) {
    static const QJsonObject all = [] {
        QFile f(":/skins.json");
        if (!f.open(QIODevice::ReadOnly))
            return QJsonObject();
        return QJsonDocument::fromJson(f.readAll()).object();
    }();
    return all.value(all.contains(name) ? name : "lcars").toObject().toVariantMap();
}

static double luminance(const QColor &c) {
    auto ch = [](double x) { return x <= 0.03928 ? x / 12.92 : std::pow((x + 0.055) / 1.055, 2.4); };
    return 0.2126 * ch(c.redF()) + 0.7152 * ch(c.greenF()) + 0.0722 * ch(c.blueF());
}

double Util::contrast(const QColor &a, const QColor &b) {
    const double la = luminance(a), lb = luminance(b);
    return (qMax(la, lb) + 0.05) / (qMin(la, lb) + 0.05);
}
