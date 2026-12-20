#pragma once
// rinkdj-deck, the Stream Deck helper (SD-11, SD-12): the app starts it with its own RCP address when the Stream
// Deck setting is on, stops it when the setting goes off and when the app quits, and starts it again if it stops by
// itself. The helper says on stdout whether it is connected to RCP and whether a deck is plugged in. Its settings
// (skin, brightness) are its own file, ~/.config/rinkdj/deck.json, which this class writes and the helper reads
// again when it changes.

#include <QJsonObject>
#include <QObject>
#include <QProcess>
#include <QTimer>

class DeckHelper : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool enabled READ enabled NOTIFY changed)
    Q_PROPERTY(bool running READ running NOTIFY changed)
    Q_PROPERTY(bool rcpConnected READ rcpConnected NOTIFY changed)
    Q_PROPERTY(bool deckConnected READ deckConnected NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
    Q_PROPERTY(QString skin READ skin WRITE setSkin NOTIFY configChanged)
    Q_PROPERTY(int brightness READ brightness WRITE setBrightness NOTIFY configChanged)

public:
    explicit DeckHelper(QObject *parent = nullptr);
    ~DeckHelper() override;

    /// The helper program: $RINKDJ_DECK, else rinkdj-deck beside this program, else on the PATH. Empty when none.
    static QString findProgram();
    void setProgram(const QString &program) { m_program = program; }
    QString program() const { return m_program; }
    /// The RCP server the helper connects to ("host:port"); "off" or empty for none: then it is not started.
    void setRcpAddress(const QString &address);
    /// Its settings file; by default $XDG_CONFIG_HOME/rinkdj/deck.json.
    void setConfigFile(const QString &file);
    QString configFile() const { return m_config; }

    bool enabled() const { return m_enabled; }
    /// On: start the helper (and keep it running); off: stop it.
    void setEnabled(bool on);
    bool running() const { return m_proc.state() != QProcess::NotRunning; }
    qint64 pid() const { return m_proc.processId(); }
    bool rcpConnected() const { return m_rcp; }
    bool deckConnected() const { return m_deck; }
    /// Why it is not running, in words for the operator; empty when it runs or is off.
    QString error() const { return m_error; }

    QString skin() const;
    void setSkin(const QString &skin);
    int brightness() const;
    void setBrightness(int value);

    /// Stops the helper and waits for it (at most 3 s; then it is killed).
    void stop();

signals:
    void changed();
    void configChanged();

private:
    void start();
    void readLines();
    QJsonObject readConfig() const;
    void writeConfig(const QString &key, const QJsonValue &value);

    QProcess m_proc;
    QTimer m_restart;
    QString m_program;
    QString m_rcpAddress;
    QString m_config;
    QString m_error;
    bool m_enabled = false;
    bool m_rcp = false;
    bool m_deck = false;
    bool m_stopping = false;
};
