#pragma once
// What this computer remembers: the skin, cover art on or off (DC-10, DC-11), where the RCP server is and the name
// the client gives it (DC-16), and the Stream Deck: on or off, its skin and brightness (SD-07, SD-12).

#include <QObject>
#include <QSettings>
#include <QStringList>

class Settings : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString skin READ skin WRITE setSkin NOTIFY skinChanged)
    Q_PROPERTY(bool covers READ covers WRITE setCovers NOTIFY coversChanged)
    Q_PROPERTY(QStringList skins READ skins CONSTANT)
    Q_PROPERTY(bool deck READ deck WRITE setDeck NOTIFY deckChanged)
    Q_PROPERTY(QString deckSkin READ deckSkin WRITE setDeckSkin NOTIFY deckSkinChanged)
    Q_PROPERTY(QString deckAnnounce READ deckAnnounce WRITE setDeckAnnounce NOTIFY deckAnnounceChanged)
    Q_PROPERTY(int deckBrightness READ deckBrightness WRITE setDeckBrightness NOTIFY deckBrightnessChanged)
    Q_PROPERTY(QString rcpAddress READ rcpAddress WRITE setRcpAddress NOTIFY rcpAddressChanged)

public:
    static inline const QString DefaultRcp = QStringLiteral("127.0.0.1:5270");

    explicit Settings(QObject *parent = nullptr);

    QString skin() const { return m_skin; }
    /// Ignores a skin that doesn't exist.
    void setSkin(const QString &skin);
    bool covers() const { return m_covers; }
    void setCovers(bool on);
    QStringList skins() const { return {"lcars", "solarized-dark", "solarized-light"}; }
    /// Drive a Stream Deck XL (key `deck`; off by default).
    bool deck() const { return m_deck; }
    void setDeck(bool on);
    /// The deck's skin (key `deck-skin`, LCARS by default; when there is none yet, the one the old helper kept in
    /// ~/.config/rinkdj/deck.json). Ignores a skin that does not exist.
    QString deckSkin() const { return m_deckSkin; }
    void setDeckSkin(const QString &skin);
    /// The deck's brightness, 0-100 (key `deck-brightness`, 70 by default).
    int deckBrightness() const { return m_deckBrightness; }
    void setDeckBrightness(int percent);
    /// How the deck's Announce key works (key `deck-announce`): `toggle` (a press lowers the music, the next brings it
    /// back; the default) or `hold` (lowered while the key is down). Ignores anything else.
    QString deckAnnounce() const { return m_deckAnnounce; }
    void setDeckAnnounce(const QString &how);
    /// The RCP server, "host:port" (key `rcp` in desktop.ini; 127.0.0.1:5270 by default, also for a value that
    /// cannot be one). Settings › Server changes it.
    QString rcpAddress() const { return m_rcp; }
    /// "host" or "host:port" (5270 then); anything else is ignored.
    void setRcpAddress(const QString &address);
    /// Can it be an RCP server's address ("host" or "host:port", not `off`)?
    Q_INVOKABLE static bool rcpValid(const QString &address);
    /// The name the client says HELLO with (key `rcp-name`); empty for the default, desktop-<hostname>.
    QString rcpName() const { return m_rcpName; }

signals:
    void skinChanged();
    void coversChanged();
    void deckChanged();
    void deckSkinChanged();
    void deckBrightnessChanged();
    void deckAnnounceChanged();
    void rcpAddressChanged();

private:
    QSettings m_store;
    QString m_skin;
    bool m_covers;
    bool m_deck;
    QString m_deckSkin;
    int m_deckBrightness;
    QString m_deckAnnounce;
    QString m_rcp;
    QString m_rcpName;
};
