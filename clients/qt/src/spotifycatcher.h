#pragma once
// Catches the browser that comes back from the Spotify sign in on 127.0.0.1:8898, and passes the address on to
// the OVCP server (SP-03). This lets the login work when the server runs on another computer. When the server runs
// here it listens on that port itself, and this one stays out of the way.

#include <QObject>
#include <QTcpServer>

class SpotifyCatcher : public QObject {
    Q_OBJECT
public:
    explicit SpotifyCatcher(quint16 port = 8898, QObject *parent = nullptr);
    /// Listen while a login is pending; true if it listens.
    bool setActive(bool on);
    bool isListening() const { return m_server.isListening(); }
    quint16 port() const { return m_server.serverPort(); }

signals:
    /// The whole address the browser came back to, such as http://127.0.0.1:8898/login?code=…&state=….
    void redirected(const QString &url);

private:
    void serve(class QTcpSocket *s);
    QTcpServer m_server;
    quint16 m_port;
};
