#pragma once
// A portable kit's Wi-Fi, in Setup › Network, and the guide of its first start (#641): the country, a network of its own with a name and
// a password, or the venue's. `NETWORK` and `NETWORK OWN|JOIN … COUNTRY SE` do the work; the kit says yes first, and then this computer
// may lose it. Which network it is on is said by KitUpdate.

#include <QObject>
#include <QVariantList>
#include <QVariantMap>

class OvcpClient;
class Settings;
struct OvcpMessage;

class KitNetwork : public QObject {
    Q_OBJECT
    /// The engine is a kit's, and this screen may change its network; it stays while the kit is away.
    Q_PROPERTY(bool on READ on NOTIFY changed)
    /// It is there: what is pressed now is heard.
    Q_PROPERTY(bool up READ up NOTIFY changed)
    /// What the kit has now: {own, password, venue, onVenue, country ("" when it is not known), knowsCountry (false: an older engine)}.
    Q_PROPERTY(QVariantMap now READ now NOTIFY changed)
    /// The countries to choose from, by name: [code, name].
    Q_PROPERTY(QVariantList countries READ countries NOTIFY changed)
    /// The networks in reach, the one it is on first: {name, needs ("nothing", "password" or "login"), says, strength, joined}.
    Q_PROPERTY(QVariantList list READ list NOTIFY changed)
    /// What the list is, when it is not only a list: "looking", "failed" or "".
    Q_PROPERTY(QString looks READ looks NOTIFY changed)
    /// It is reached by a number, which will not be its number on the venue's network.
    Q_PROPERTY(bool byNumber READ byNumber NOTIFY changed)
    /// The guide: "" (not open), "ask", or "join" when it is on its way: then `to` is what to join.
    Q_PROPERTY(QString guide READ guide NOTIFY changed)
    /// {name, password, venue (it is the venue's)}: the network that was chosen last, until the kit is found there; else empty.
    Q_PROPERTY(QVariantMap to READ to NOTIFY changed)
    /// Why it was not done.
    Q_PROPERTY(QString wrong READ wrong NOTIFY changed)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    /// The guide may open by itself now: no music, no game, and nothing else that is over the page.
    Q_PROPERTY(bool may MEMBER m_may WRITE setMay NOTIFY mayChanged)

public:
    KitNetwork(OvcpClient *client, Settings *settings, QObject *parent = nullptr);

    bool on() const;
    bool up() const;
    QVariantMap now() const;
    QVariantList countries() const;
    QVariantList list() const;
    QString looks() const { return m_looks; }
    bool byNumber() const;
    QString guide() const { return m_guide; }
    QVariantMap to() const { return m_to; }
    QString wrong() const { return m_wrong; }
    bool busy() const { return m_busy; }
    void setMay(bool may);

    /// The password of its own network, and what it is on now: when the page opens.
    Q_INVOKABLE void read();
    Q_INVOKABLE void look();
    Q_INVOKABLE void own(const QString &name, const QString &password, const QString &country);
    /// `needs` is the network's in the list; empty for one written by hand.
    Q_INVOKABLE void join(const QString &name, const QString &password, const QString &needs, const QString &country);
    Q_INVOKABLE void openGuide();
    /// Closed without a choice: it does not come by itself again on this computer, until the kit is new again.
    Q_INVOKABLE void skip();
    /// Another try now to find the kit.
    Q_INVOKABLE void again();

signals:
    void changed();
    void mayChanged();
    void toast(const QString &text);

private:
    void onState();
    void move(const QString &line, const QString &name, const QString &password, bool venue);

    OvcpClient *m_client;
    Settings *m_settings;
    QVariantList m_list;
    QVariantMap m_to;
    QString m_looks, m_guide, m_wrong, m_password;
    bool m_may = false, m_busy = false, m_left = false, m_read = false; // it has left the network it was on; its state has been read since
};
