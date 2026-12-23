#include "names.h"
#include "spotifycatcher.h"

#include <QTcpSocket>

SpotifyCatcher::SpotifyCatcher(quint16 port, QObject *parent) : QObject(parent), m_port(port) {
    connect(&m_server, &QTcpServer::newConnection, this, [this] {
        while (QTcpSocket *s = m_server.nextPendingConnection()) {
            connect(s, &QTcpSocket::disconnected, s, &QObject::deleteLater);
            connect(s, &QTcpSocket::readyRead, this, [this, s] { serve(s); });
        }
    });
}

bool SpotifyCatcher::setActive(bool on) {
    if (!on) {
        m_server.close();
        return false;
    }
    if (m_server.isListening())
        return true;
    return m_server.listen(QHostAddress::LocalHost, m_port);
}

void SpotifyCatcher::serve(QTcpSocket *s) {
    const QByteArray head = s->peek(8192);
    if (!head.contains("\r\n\r\n") && head.size() < 8192)
        return; // wait for the whole request
    const QList<QByteArray> line = head.left(head.indexOf("\r\n")).split(' ');
    const QString path = line.size() >= 2 ? QString::fromLatin1(line[1]) : QString();
    s->readAll();
    QByteArray status = "200 OK";
    QString body;
    if (line.value(0) == "GET" && path.startsWith("/login")) {
        emit redirected(QStringLiteral("http://127.0.0.1:%1%2").arg(m_server.serverPort()).arg(path));
        body = tr("%1 is finishing the Spotify login. You can close this page and go back to %1.").arg(Names::desktop());
    } else {
        status = "404 Not Found";
    }
    const QByteArray page = body.isEmpty() ? QByteArray()
        : "<!doctype html><meta charset=utf-8><title>" + Names::desktop().toUtf8() + "</title><body style=\"font:18px sans-serif;margin:3em\"><p>" + body.toHtmlEscaped().toUtf8() + "</p>";
    s->write("HTTP/1.1 " + status + "\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: " + QByteArray::number(page.size())
             + "\r\nConnection: close\r\n\r\n" + page);
    s->disconnectFromHost();
}
