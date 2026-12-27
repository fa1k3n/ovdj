#include "ovcpcard.h"

#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcpline.h"
#include "ovcprules.h"
#include "ovcpviews.h"

#include <QJsonDocument>

using namespace OvcpRules;

OvcpCard::OvcpCard(OvcpClient *client, OvcpGame *game, OvcpViews *views, QObject *parent) : QObject(parent), m_client(client), m_game(game), m_views(views) {}

void OvcpCard::send(const QString &cmd, std::function<void(bool)> done) {
    sent << cmd;
    const QString id = m_client->request(cmd, [this, done](const OvcpMessage &m) {
        if (!m.ok()) {
            const QString why = refusalReason(m.head);
            emit toast(tr("The card: %1").arg(why.isEmpty() ? tr("the server refused it") : why));
            // as the server has it
            m_client->request("CARD", [this](const OvcpMessage &m) {
                if (m.ok())
                    m_game->setCard(m.json().value("card").toObject());
            });
        }
        if (done)
            done(m.ok());
    });
    if (id.isEmpty())
        emit toast(tr("The card: %1").arg(tr("not connected to the server")));
}

QJsonArray OvcpCard::matches() const { return m_game->cardIs().value("matches").toArray(); }

void OvcpCard::set(const QJsonArray &matches, int now) {
    if (!m_client->connected())
        return emit toast(tr("The card: %1").arg(tr("not connected to the server")));
    QJsonObject card = m_game->cardIs();
    const int was = card.value("now").toInt();
    card["matches"] = matches;
    card["now"] = matches.isEmpty() ? 0 : std::clamp(now ? now : was, 1, int(matches.size()));
    const QString cmd = "CARD SET " + QString::fromUtf8(QJsonDocument(card).toJson(QJsonDocument::Compact));
    m_game->setCard(card);
    send(cmd);
}

void OvcpCard::addMatch() { set(matches() + QJsonValue(QJsonObject{{"name", ""}, {"people", QJsonArray()}})); }

void OvcpCard::nameMatch(int n, const QString &name) {
    QJsonArray all = matches();
    if (n < 1 || n > all.size())
        return;
    QJsonObject m = all[n - 1].toObject();
    if (m.value("name").toString() == name.trimmed())
        return;
    m["name"] = name.trimmed();
    all[n - 1] = m;
    set(all);
}

void OvcpCard::moveMatch(int n, int to) {
    QJsonArray all = matches();
    if (n < 1 || n > all.size() || to < 1 || to > all.size() || n == to)
        return;
    const QJsonValue m = all.takeAt(n - 1);
    all.insert(to - 1, m);
    const int now = m_game->cardIs().value("now").toInt();
    set(all, now == n ? to : now > n && now <= to ? now - 1 : now < n && now >= to ? now + 1 : now);
}

void OvcpCard::removeMatch(int n) {
    QJsonArray all = matches();
    if (n < 1 || n > all.size())
        return;
    all.removeAt(n - 1);
    const int now = m_game->cardIs().value("now").toInt();
    set(all, now > n ? now - 1 : now);
}

void OvcpCard::put(const QString &addr, int n) {
    QJsonArray all = matches();
    if (n < 1 || n > all.size() + 1 || !m_game->onCard(addr))
        return;
    if (n > all.size())
        all << QJsonObject{{"name", ""}, {"people", QJsonArray()}};
    QJsonObject m = all[n - 1].toObject();
    QJsonArray people = m.value("people").toArray();
    if (people.contains(addr))
        return;
    people << addr;
    m["people"] = people;
    all[n - 1] = m;
    set(all);
}

void OvcpCard::takeOut(const QString &addr, int n) {
    QJsonArray all = matches();
    if (n < 1 || n > all.size())
        return;
    QJsonObject m = all[n - 1].toObject();
    QJsonArray people;
    for (const QJsonValue &p : m.value("people").toArray())
        if (p.toString() != addr)
            people << p;
    m["people"] = people;
    all[n - 1] = m;
    set(all);
}

void OvcpCard::trade(const QString &addr, int from, int to) {
    QVariantList in;
    const QJsonArray all = matches();
    for (int i = 1; i <= all.size(); ++i)
        if (i == to || (i != from && all[i - 1].toObject().value("people").toArray().contains(addr)))
            in << i;
    into(addr, in);
}

void OvcpCard::into(const QString &addr, const QVariantList &numbers) {
    QJsonArray all = matches();
    for (int i = 0; i < all.size(); ++i) {
        QJsonObject m = all[i].toObject();
        QJsonArray people = m.value("people").toArray();
        const bool in = people.contains(addr), wanted = numbers.contains(i + 1);
        if (in == wanted)
            continue;
        if (wanted)
            people << addr;
        else
            for (int k = int(people.size()) - 1; k >= 0; --k)
                if (people[k].toString() == addr)
                    people.removeAt(k);
        m["people"] = people;
        all[i] = m;
    }
    if (all != matches())
        set(all);
}

void OvcpCard::save(const QString &addr, const QVariantMap &is) {
    const QString name = is.value("name").toString().trimmed(), color = is.value("color").toString(), sting = is.value("sting").toString(), theme = is.value("theme").toString();
    if (name.isEmpty())
        return;
    if (addr.isEmpty()) {
        const QString as = newLane(m_game->channels(), m_game->music());
        if (as.isEmpty() || !m_client->connected())
            return emit toast(tr("The card: %1").arg(tr("not connected to the server")));
        // on the card before the lane is there: it never gets a shortcut of its own
        const QJsonObject was = m_game->cardIs();
        QJsonObject card = was;
        card["people"] = card.value("people").toArray() + QJsonValue(as);
        QJsonArray all = card.value("matches").toArray();
        for (const QVariant &n : is.value("matches").toList())
            if (const int i = n.toInt() - 1; i >= 0 && i < all.size()) {
                QJsonObject m = all[i].toObject();
                m["people"] = m.value("people").toArray() + QJsonValue(as);
                all[i] = m;
            }
        card["matches"] = all;
        m_game->setCard(card);
        // as those that the game type has: a press cuts in, and it can be pressed again and again
        send(QString("LANE ADD %1 %2 LOOP ON COLOR %3 ICON star").arg(as, OvcpLine::quote(name), color.isEmpty() ? red() : color), [this, was, card, as, sting, theme](bool ok) {
            if (!ok)
                return m_game->setCard(was);
            // with what was changed on it meanwhile
            const QJsonObject is = m_game->onCard(as) ? m_game->cardIs() : card;
            m_game->setCard(is);
            send("CARD SET " + QString::fromUtf8(QJsonDocument(is).toJson(QJsonDocument::Compact)));
            QJsonObject before;
            for (const QString &clip : {sting, theme})
                if (!clip.isEmpty()) {
                    const QJsonObject e = joinedBy({{"clip", clip}}, before.isEmpty() ? "end" : "cut", 0, before);
                    send(loadAgain(as, e, before.isEmpty() ? 1 : 2));
                    before = e;
                }
        });
        return;
    }
    const QJsonObject l = m_game->lane(addr);
    QString set;
    if (name != l.value("name").toString())
        set += " NAME " + OvcpLine::quote(name);
    if (!color.isEmpty() && color != l.value("color").toString())
        set += " COLOR " + color;
    if (!set.isEmpty())
        send("LANE SET " + addr + set);
    m_views->setEntrance(addr, sting, theme);
    into(addr, is.value("matches").toList());
}

void OvcpCard::openMedia(const QString &clip) { emit mediaAsked(clip); }

void OvcpCard::removePerson(const QString &addr) { send("LANE REMOVE " + addr); }
