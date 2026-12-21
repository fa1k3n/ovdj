#pragma once
// Settings › Game type on RCP (#49, #65): the lanes of a game and the songs prepared on them, as a file. Load one
// (shipped with the app, or a file): the server says what it would do (GAMETYPE CHECK), the operator confirms, then
// GAMETYPE LOAD. Save the setup as a file (GAMETYPE GET). On a server with no pads, the standard one in one click.
// The same as the web screen's Setup › Game type (clients/rcp-web).

#include <QJsonObject>
#include <QObject>
#include <QVariantList>
#include <QVariantMap>

class RcpClient;
class RcpGame;
struct RcpMessage;

class RcpGameTypes : public QObject {
    Q_OBJECT
    /// The game types shipped with the app: {file, name, description, standard}.
    Q_PROPERTY(QVariantList shipped READ shipped CONSTANT)
    /// The pads now: {name, icon, color, pad}, slot pads first.
    Q_PROPERTY(QVariantList now READ now NOTIFY changed)
    /// "Saturday · 7 pads, 2 sound effects", or "No pads yet: load a game type."
    Q_PROPERTY(QString nowText READ nowText NOTIFY changed)
    /// The preview card, empty when none: {kind: "preview"|"done"|"error", title, name, description, after, gone,
    /// missing, mustStop}.
    Q_PROPERTY(QVariantMap preview READ preview NOTIFY previewChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY previewChanged)

public:
    /// `dir`: where the shipped game types are (index.json and the files), a qrc path in the app.
    RcpGameTypes(RcpClient *client, RcpGame *game, const QString &dir = ":/gametypes", QObject *parent = nullptr);

    QVariantList shipped() const { return m_shipped; }
    QVariantList now() const;
    QString nowText() const;
    QVariantMap preview() const { return m_preview; }
    bool busy() const { return m_busy; }

    /// Preview a shipped game type (its file name in index.json); the standard one loads at once on a server
    /// with no pads.
    Q_INVOKABLE void loadShipped(const QString &file);
    /// Preview a game type file on this computer (a path or a file:// URL).
    Q_INVOKABLE void loadFile(const QString &pathOrUrl);
    /// Preview a game type from its text.
    Q_INVOKABLE void previewText(const QString &text);
    /// Load the game type previewed.
    Q_INVOKABLE void confirm();
    Q_INVOKABLE void cancel();
    /// The standard game type in one click: at once on a server with no pads, else through the preview.
    Q_INVOKABLE void loadStandard();
    /// Save the setup as a game type named `name` to a file (a path or a file:// URL; a folder gets the name's file).
    Q_INVOKABLE void save(const QString &name, const QString &pathOrUrl);
    /// The file name a game type of this name is saved as.
    Q_INVOKABLE QString fileName(const QString &name) const;

    /// Each command sent, for the tests.
    QStringList sent;

signals:
    void changed();
    void previewChanged();
    void toast(const QString &text);
    /// Saved to this path.
    void savedTo(const QString &path);

private:
    QString readShipped(const QString &file) const;
    void load(const QString &json, const QString &name);
    bool hasLanes() const;

    RcpClient *m_client;
    RcpGame *m_game;
    QString m_dir;
    QVariantList m_shipped;
    QVariantMap m_preview;
    QString m_json; // the game type previewed, as one line
    bool m_busy = false;
};
