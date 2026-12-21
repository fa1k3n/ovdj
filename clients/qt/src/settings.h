#pragma once
// What this computer remembers: the skin, cover art on or off, where the engine is (DC-02, DC-10, DC-11), and
// where the RCP server is and the name the client gives it (DC-16), and whether it runs the Stream Deck helper (SD-12).

#include <QObject>
#include <QSettings>
#include <QStringList>

class Settings : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString skin READ skin WRITE setSkin NOTIFY skinChanged)
    Q_PROPERTY(bool covers READ covers WRITE setCovers NOTIFY coversChanged)
    Q_PROPERTY(QString engineUrl READ engineUrl WRITE setEngineUrl NOTIFY engineUrlChanged)
    Q_PROPERTY(QStringList skins READ skins CONSTANT)
    Q_PROPERTY(bool deck READ deck WRITE setDeck NOTIFY deckChanged)
    Q_PROPERTY(QString rcpAddress READ rcpAddress WRITE setRcpAddress NOTIFY rcpAddressChanged)

public:
    static inline const QString DefaultUrl = QStringLiteral("ws://127.0.0.1:7878/ws");
    static inline const QString DefaultRcp = QStringLiteral("127.0.0.1:5270");

    explicit Settings(QObject *parent = nullptr);

    QString skin() const { return m_skin; }
    /// Ignores a skin that doesn't exist.
    void setSkin(const QString &skin);
    bool covers() const { return m_covers; }
    void setCovers(bool on);
    QString engineUrl() const { return m_url; }
    /// Accepts host, host:port or a ws:// URL; anything else is ignored.
    void setEngineUrl(const QString &url);
    QStringList skins() const { return {"lcars", "solarized-dark", "solarized-light"}; }
    /// Run the Stream Deck helper, rinkdj-deck (key `deck`; off by default).
    bool deck() const { return m_deck; }
    void setDeck(bool on);
    /// The RCP server, "host:port" (key `rcp` in desktop.ini; `off` for none). Settings › Server changes it.
    QString rcpAddress() const { return m_rcp; }
    /// "host" or "host:port" (5270 then); anything else, and `off`, is ignored (turning RCP off is desktop.ini's).
    void setRcpAddress(const QString &address);
    /// Can it be an RCP server's address ("host" or "host:port", not `off`)?
    Q_INVOKABLE static bool rcpValid(const QString &address);
    /// An RCP server is set in desktop.ini (not `off`): In-game is the RCP one (#14).
    bool rcpConfigured() const { return m_rcpSet; }
    /// The name the client says HELLO with (key `rcp-name`); empty for the default, desktop-<hostname>.
    QString rcpName() const { return m_rcpName; }

    /// "nuc.local" → "ws://nuc.local:7878/ws"; empty when it cannot be an engine address.
    static QString normalizeUrl(const QString &text);

signals:
    void skinChanged();
    void coversChanged();
    void engineUrlChanged();
    void deckChanged();
    void rcpAddressChanged();

private:
    QSettings m_store;
    QString m_skin;
    bool m_covers;
    bool m_deck;
    QString m_url;
    QString m_rcp;
    QString m_rcpName;
    bool m_rcpSet = false;
};
