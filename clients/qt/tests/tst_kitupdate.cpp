// A portable kit's updates (#490, DC-175, DC-176) against a fake engine, whose web port takes what is sent, and a fake GitHub.
#include "boxkeys.h"
#include "kitupdate.h"
#include "ovcpclient.h"
#include "settings.h"

#include <QDir>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QRegularExpression>
#include <QSignalSpy>
#include <QStandardPaths>
#include <QSslServer>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

/// The engine on OVCP.
class FakeKit : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QPointer<QTcpSocket> sock;
    QStringList lines;
    QString access = "full", update, network;
    /// A box's encrypted port (#664), and what HELLO says of it.
    QSslServer secure;
    QString says664;

    FakeKit() {
        server.listen(QHostAddress::LocalHost);
        take(&server);
        take(&secure);
    }
    void take(QTcpServer *from) {
        connect(from, &QTcpServer::pendingConnectionAvailable, this, [this, from] {
            sock = from->nextPendingConnection();
            const auto read = [this] {
                while (sock && sock->canReadLine()) {
                    const QString line = QString::fromUtf8(sock->readLine()).trimmed(), cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
                    lines << cmd;
                    QString out = "202 " + name + " OK";
                    if (name == "HELLO")
                        out = QString("201 HELLO OK\r\n{\"access\":\"%1\"%2}").arg(access, says664);
                    else if (cmd == "SUBSCRIBE")
                        out = "201 SUBSCRIBE OK\r\n{\"channels\":{}" + (update.isEmpty() ? "" : ",\"update\":" + update) + (network.isEmpty() ? "" : ",\"network\":" + network) + "}";
                    else if (name == "CLS" || name == "SESSION" || name == "STREAMING" || name == "MEDIA")
                        out = "200 " + name + " OK\r\n";
                    sock->write(("RES " + line.section(' ', 1, 1) + " " + out + "\r\n").toUtf8());
                }
            };
            connect(sock, &QTcpSocket::readyRead, this, read);
            read(); // what came with the end of the handshake
        });
    }
    ~FakeKit() override { gone(); }
    void gone() {
        if (sock) {
            sock->disconnect(this);
            sock->abort();
        }
    }
    void moves(const QString &n) { sock->write(("101 NETWORK\r\n" + n + "\r\n").toUtf8()); }
    void says(const QString &u) {
        update = u;
        if (sock)
            sock->write(("101 UPDATE\r\n" + u + "\r\n").toUtf8());
    }
};

/// HTTP, for GitHub and for the kit's web port. `answers` has what a path gets; one that is not there stands still.
class FakeWeb : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QMap<QString, QByteArray> answers;
    QStringList heads;
    /// Those of `heads` that came encrypted.
    QStringList encrypted;
    QByteArray body;
    int closed = 0;

    QSslServer secure;

    FakeWeb() {
        server.listen(QHostAddress::LocalHost);
        take(&server);
        take(&secure);
    }
    void take(QTcpServer *from) {
        connect(from, &QTcpServer::pendingConnectionAvailable, this, [this, from] {
            auto *s = from->nextPendingConnection();
            auto *in = new QByteArray;
            connect(s, &QObject::destroyed, this, [in] { delete in; });
            connect(s, &QTcpSocket::disconnected, this, [this] { ++closed; });
            const auto read = [this, s, in] {
                *in += s->readAll();
                const auto end = in->indexOf("\r\n\r\n");
                if (end < 0)
                    return;
                const QString head = QString::fromUtf8(in->first(end));
                static const QRegularExpression size("content-length: (\\d+)", QRegularExpression::CaseInsensitiveOption);
                body = in->mid(end + 4);
                if (heads.isEmpty() || heads.last() != head) {
                    heads << head;
                    if (qobject_cast<QSslSocket *>(s))
                        encrypted << head;
                }
                const QString path = head.section(' ', 1, 1);
                if (body.size() < size.match(head).captured(1).toLongLong() || !answers.contains(path))
                    return;
                s->write(answers[path]);
                s->disconnectFromHost();
            };
            connect(s, &QTcpSocket::readyRead, this, read);
            read();
        });
    }
    static QByteArray http(const QByteArray &body, const char *code = "200 OK") { return QByteArray("HTTP/1.1 ") + code + "\r\nConnection: close\r\nContent-Length: " + QByteArray::number(body.size()) + "\r\n\r\n" + body; }
    QString at(const QString &path) const { return QString("http://127.0.0.1:%1%2").arg(server.serverPort()).arg(path); }
};

class TestKitUpdate : public QObject {
    Q_OBJECT
    QTemporaryDir dir;
    FakeKit *kit = nullptr;
    FakeWeb *web = nullptr;
    OvcpClient *client = nullptr;
    Settings *settings = nullptr;
    KitUpdate *up = nullptr;
    QDateTime now;
    const QByteArray file = QByteArray(3'000'000, 'u');

    QString told(const QString &state, const QString &more = {}) const {
        return QString(R"({"state":"%1","running":"1.0","arch":"aarch64","at":%2,"port":%3%4})").arg(state).arg(++const_cast<TestKitUpdate *>(this)->m_at).arg(web->server.serverPort()).arg(more);
    }
    int m_at = 100;
    void release(const QString &version, const QString &arch = "aarch64", const QString &more = {}) {
        const QString name = QString("ovdj-kit-%1-%2.ovdj-update").arg(version, arch);
        QJsonObject o{{"tag_name", "v" + version}, {"html_url", web->at("/v" + version)}};
        if (!more.isEmpty())
            o[more] = true;
        o["assets"] = QJsonArray{QJsonObject{{"name", "other.rpm"}, {"size", 1}, {"browser_download_url", "x"}},
                                 QJsonObject{{"name", name}, {"size", file.size()}, {"browser_download_url", web->at("/file")}}};
        web->answers["/latest"] = FakeWeb::http(QJsonDocument(o).toJson());
        web->answers["/file"] = FakeWeb::http(file);
        web->answers["/update"] = FakeWeb::http(R"({"ok":true})");
    }
    void start() {
        delete up;
        up = new KitUpdate(client, settings, web->at("/latest"), [this] { return now; });
        client->setAddress(QString("127.0.0.1:%1").arg(kit->server.serverPort()));
        client->start();
        QTRY_VERIFY(client->connected());
        QTRY_VERIFY(client->state().contains("channels"));
    }
    QString state() const { return up->row().value("state").toString(); }
    QString title() const { return up->row().value("title").toString(); }
    QString text() const { return up->row().value("text").toString(); }
    QStringList buttons() const {
        QStringList l;
        for (const QVariant &b : up->row().value("buttons").toList())
            l << b.toMap().value("is").toString();
        return l;
    }

private slots:
    void initTestCase() {
        qputenv("XDG_DATA_HOME", dir.filePath("data").toUtf8());
        QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, dir.path());
    }
    void init() {
        QFile::remove(dir.filePath("ovdj-desktop/desktop.ini"));
        QDir(KitUpdate::folder()).removeRecursively();
        now = QDateTime(QDate(2027, 2, 15), QTime(18, 2));
        kit = new FakeKit;
        web = new FakeWeb;
        client = new OvcpClient;
        client->setLate(30000); // the server is in this program too: when a busy computer holds it up, neither is dead (#632)
        settings = new Settings;
    }
    void cleanup() {
        delete std::exchange(up, nullptr);
        delete settings;
        delete client;
        delete kit;
        delete web;
    }

    void anotherServerIsNoKit() {
        start();
        QTest::qWait(100);
        QVERIFY(!up->shown());
        QVERIFY(up->network().isEmpty());
        QVERIFY(web->heads.isEmpty()); // and nothing is asked of anybody
    }
    void aScreenThatLooksOnlyHasNothingToDoWithIt() {
        kit->access = "readonly";
        kit->update = told("none");
        start();
        QTest::qWait(100);
        QVERIFY(!up->shown());
    }
    void nothingNew() {
        web->answers["/latest"] = FakeWeb::http("{}", "404 Not Found");
        kit->update = told("none");
        start();
        QTRY_COMPARE(text(), "The newest version. Looked for today, 18:02.");
        QCOMPARE(title(), "OV DJ 1.0");
        QCOMPARE(buttons(), QStringList({"file", "look"}));
        QVERIFY(!up->asks() && up->notice().isEmpty());
        // GitHub is told nothing of who asks
        const QString head = web->heads.first().toLower();
        QVERIFY(head.contains("user-agent: ov dj") && !head.contains("cookie") && !head.contains("referer") && !head.contains("authorization"));
        web->server.close();
        up->press("look");
        QTRY_VERIFY(text().startsWith("This computer is not on the internet"));
    }
    void whatIsNoReleaseForItIsNotOffered_data() {
        QTest::addColumn<QString>("version");
        QTest::addColumn<QString>("arch");
        QTest::addColumn<QString>("more");
        QTest::newRow("pre-release") << "1.1" << "aarch64" << "prerelease";
        QTest::newRow("draft") << "1.1" << "aarch64" << "draft";
        QTest::newRow("nightly") << "1.0.0.20270101" << "aarch64" << "";
        QTest::newRow("older") << "0.9" << "aarch64" << "";
        QTest::newRow("same") << "1.0.0" << "aarch64" << "";
        QTest::newRow("another processor") << "1.1" << "x86_64" << "";
    }
    void whatIsNoReleaseForItIsNotOffered() {
        QFETCH(QString, version);
        QFETCH(QString, arch);
        QFETCH(QString, more);
        release(version, arch, more);
        kit->update = told("none");
        start();
        QTRY_VERIFY(text().startsWith("The newest version."));
        QCOMPARE(state(), "none");
    }
    void aNewOneIsFetchedAndSentAndWaits() {
        release("1.10");
        kit->update = told("none");
        start();
        QTRY_COMPARE(state(), "ready");
        QCOMPARE(title(), "OV DJ 1.10 is ready for OV DJ Engine");
        QCOMPARE(text(), "It has 1.0 now. It takes about 5 minutes, and OV DJ Engine starts again once.");
        QVERIFY(up->asks());
        QCOMPARE(up->notice().value("text").toString(), "OV DJ 1.10. It takes about 5 minutes, when nothing plays.");
        QSignalSpy link(up, &KitUpdate::openLink);
        up->press("news");
        QCOMPARE(link.first().first().toString(), web->at("/v1.10"));
        up->answer(true);
        QVERIFY(up->notice().isEmpty());
        QTRY_COMPARE(state(), "waiting");
        QCOMPARE(web->body, file);
        QVERIFY(web->heads.last().startsWith("POST /update "));
        QVERIFY(!web->heads.last().contains("authorization", Qt::CaseInsensitive)); // not paired: on the kit's own network
        kit->says(told("waiting", R"(,"version":"1.10")"));
        QTRY_COMPARE(buttons(), QStringList{"later"});
        QCOMPARE(title(), "1.10 is on OV DJ Engine, and waits");
        // it starts again: said also while it is away, and after
        kit->says(told("restarting", R"(,"version":"1.10")"));
        QTRY_COMPARE(state(), "restarting");
        kit->gone();
        QTRY_VERIFY(!client->connected());
        now = now.addSecs(90);
        QCOMPARE(state(), "restarting");
        QCOMPARE(up->row().value("done").toDouble(), .5);
        QVERIFY(up->shown());
        kit->update = QString(told("updated", R"(,"version":"1.10")")).replace(R"("running":"1.0")", R"("running":"1.10")");
        QTRY_COMPARE_WITH_TIMEOUT(state(), "updated", 15000);
        QCOMPARE(title(), "OV DJ Engine is updated to 1.10");
        QVERIFY(QDir(KitUpdate::folder()).entryList(QDir::Files).isEmpty()); // no longer needed here
        up->press("ok");
        QCOMPARE(state(), "none");
    }
    void itIsStoppedOnTheWay() {
        release("1.1");
        web->answers.remove("/update");
        kit->update = told("none");
        start();
        QTRY_COMPARE(state(), "ready");
        up->press("install");
        QTRY_COMPARE(state(), "sending");
        QCOMPARE(title(), "Sending 1.1 to OV DJ Engine");
        QCOMPARE(buttons(), QStringList{"stop"});
        QTRY_VERIFY(web->heads.last().startsWith("POST"));
        const int closed = web->closed;
        up->press("stop");
        QCOMPARE(state(), "ready");
        QTRY_VERIFY(web->closed > closed);
        // what was fetched is here still: sent again without GitHub
        web->answers.remove("/file");
        web->answers["/update"] = FakeWeb::http(R"({"error":"busy"})", "409 Conflict");
        up->press("install");
        QTRY_COMPARE(title(), "OV DJ Engine is busy with an update already");
        QCOMPARE(buttons(), QStringList{"install"});
        web->answers["/update"] = "";
        up->press("install");
        QTRY_COMPARE_WITH_TIMEOUT(title(), "The update was not sent", 15000);
        QCOMPARE(buttons(), QStringList{"install"});
    }
    /// The kit refuses a large file at its beginning (#554): the connection ends on what is sent, and the state says why a moment later.
    void aFileThatIsRefusedWhileItIsSentSaysWhy() {
        release("1.1");
        web->answers["/update"] = ""; // closed without an answer
        kit->update = told("refused", R"(,"why":"older","by":"screen")"); // of another file, before
        start();
        QTRY_COMPARE(title(), "OV DJ Engine has a newer version already");
        up->press("ok");
        QTRY_COMPARE(state(), "ready");
        up->press("install");
        QTRY_VERIFY(!web->heads.isEmpty() && web->heads.last().startsWith("POST") && web->closed >= 3);
        QTest::qWait(300);
        QCOMPARE(state(), "sending"); // no word of a lost connection meanwhile
        kit->says(told("refused", R"(,"why":"space","by":"screen")"));
        QTRY_COMPARE(title(), "There is no room for the update on OV DJ Engine");
        QCOMPARE(buttons(), QStringList{"ok"});
        QVERIFY(!QDir(KitUpdate::folder()).entryList(QDir::Files).isEmpty()); // it is whole: kept
        QTest::qWait(5500);
        QCOMPARE(title(), "There is no room for the update on OV DJ Engine");
        up->press("ok");
        QTRY_COMPARE(state(), "ready");
        up->press("install");
        QTRY_VERIFY(web->closed >= 4);
        kit->says(told("refused", R"(,"why":"signature","by":"screen")"));
        QTRY_COMPARE(title(), "That is not an update from OV DJ");
        QVERIFY(QDir(KitUpdate::folder()).entryList(QDir::Files).isEmpty()); // the next press fetches it again
    }
    void aFetchThatBreaksOffLeavesNothing() {
        release("1.1");
        web->answers["/file"].chop(1000);
        kit->update = told("none");
        start();
        QTRY_COMPARE(state(), "ready");
        up->press("install");
        QTRY_COMPARE(title(), "The update could not be fetched");
        QVERIFY(QDir(KitUpdate::folder()).entryList(QDir::Files).isEmpty());
        QVERIFY(up->asks());
    }
    void itIsFetchedWhileTheKitIsAway() {
        // met once, and then at home, on the internet
        kit->update = told("none");
        web->answers["/latest"] = FakeWeb::http("{}", "404 Not Found");
        start();
        QTRY_COMPARE(state(), "none");
        QTRY_VERIFY(text().startsWith("The newest"));
        kit->gone();
        client->stop();
        QTRY_VERIFY(!client->connected());
        QVERIFY(!up->shown());
        release("1.1");
        up->press("look");
        QTRY_VERIFY(up->shown());
        QCOMPARE(buttons(), QStringList({"news", "fetch"}));
        QVERIFY(up->notice().isEmpty()); // nothing can be installed here
        up->press("fetch");
        QTRY_COMPARE(text(), "It is on this computer. Connect to OV DJ Engine to install it.");
        // and at the arena, without it; the app was closed meanwhile
        web->answers.remove("/latest");
        web->answers.remove("/file");
        start();
        QTRY_COMPARE(buttons(), QStringList({"news", "install"}));
        up->press("install");
        QTRY_COMPARE(state(), "waiting");
        QCOMPARE(web->body, file);
    }
    // DC-183
    void theNetworkIsSaid() {
        const auto is = [this] { return QStringList{up->network().value("title").toString(), up->network().value("text").toString(), up->network().value("wrong").toString()}; };
        kit->network = R"({"wifi":"own","own":"OV DJ","venue":null,"address":"10.42.0.1","error":null})";
        start();
        QTRY_COMPARE(is(), QStringList({"On its own network, OV DJ", "At 10.42.0.1 (ovdj.local)", ""}));
        kit->moves(R"({"wifi":"venue","own":"OV DJ","venue":"Norrvik Arena","address":null,"error":null})");
        QTRY_COMPARE(is(), QStringList({"Joining Norrvik Arena …", "It may take a minute. If it cannot, its own network OV DJ comes back.", ""}));
        kit->moves(R"({"wifi":"venue","own":"OV DJ","venue":"Norrvik Arena","address":"192.168.7.31","error":null})");
        QTRY_COMPARE(is(), QStringList({"On Norrvik Arena", "At 192.168.7.31 (ovdj.local)", ""}));
        kit->moves(R"({"wifi":"own","own":"OV DJ","venue":"Norrvik Arena","address":"10.42.0.1","error":"the network Norrvik Arena is gone, so Engine makes its own"})");
        QTRY_COMPARE(is(), QStringList({"On its own network, OV DJ", "At 10.42.0.1 (ovdj.local)", "The network Norrvik Arena is gone, so Engine makes its own."}));
    }
    void notNowIsAskedAgainTomorrow() {
        kit->update = told("waiting", R"(,"version":"1.1","by":"stick")");
        start();
        QTRY_COMPARE(title(), "The USB stick has OV DJ 1.1");
        up->press("later");
        QTRY_VERIFY(kit->lines.contains("UPDATE LATER"));
        kit->says(told("ready", R"(,"version":"1.1","by":"stick")"));
        QTRY_COMPARE(state(), "ready");
        QVERIFY(up->notice().isEmpty());
        now = now.addDays(1);
        QVERIFY(!up->notice().isEmpty());
        up->answer(false);
        QVERIFY(up->notice().isEmpty());
        now = now.addDays(5);
        QVERIFY(up->notice().isEmpty()); // once for each version
        // it is on the kit already: nothing is sent
        up->press("install");
        QTRY_VERIFY(kit->lines.contains("UPDATE INSTALL"));
        QCOMPARE(web->heads.filter("POST").size(), 0);
    }
    void whatWentWrong_data() {
        QTest::addColumn<QString>("say");
        QTest::addColumn<QString>("title");
        QTest::addColumn<QString>("text");
        const auto refused = [](const QString &why, const QString &by = "screen") { return QString(R"("state":"refused","why":"%1","by":"%2")").arg(why, by); };
        QTest::newRow("back") << R"("state":"back","version":"1.1")" << "The update to 1.1 did not work" << "OV DJ Engine is back on 1.0, as before. Nothing is lost.";
        QTest::newRow("signature, stick") << refused("signature", "stick") << "That is not an update from OV DJ" << "The file on the USB stick was not taken. Nothing was changed.";
        QTest::newRow("signature") << refused("signature") << "That is not an update from OV DJ" << "The file was not taken. Nothing was changed.";
        QTest::newRow("damaged") << refused("damaged") << "The update is damaged" << "";
        QTest::newRow("nightly") << refused("nightly") << "That is a nightly build" << "";
        QTest::newRow("arch") << refused("arch") << "That update is for another kind of computer" << "";
        QTest::newRow("same") << refused("same") << "OV DJ Engine has that version already" << "";
        QTest::newRow("older") << refused("older") << "OV DJ Engine has a newer version already" << "";
        QTest::newRow("space") << refused("space") << "There is no room for the update on OV DJ Engine" << "";
        QTest::newRow("failed before") << refused("failed-before", "stick") << "That update did not work before" << "";
        QTest::newRow("install") << refused("install") << "The update could not be installed" << "OV DJ Engine goes on with 1.0, as before.";
    }
    void whatWentWrong() {
        QFETCH(QString, say);
        QFETCH(QString, title);
        QFETCH(QString, text);
        kit->update = QString(R"({"running":"1.0","arch":"aarch64","at":7,%1})").arg(say);
        start();
        QTRY_COMPARE(this->title(), title);
        if (!text.isEmpty())
            QCOMPARE(this->text(), text);
        QCOMPARE(up->row().value("tone").toString(), "warn");
        QVERIFY(up->asks());
        up->press("ok");
        QCOMPARE(state(), "none");
        // the same once more is told again
        kit->says(QString(R"({"running":"1.0","arch":"aarch64","at":8,%1})").arg(say));
        QTRY_COMPARE(this->title(), title);
    }
    void oneThatWasTakenBackIsNotOfferedAgain() {
        release("1.1");
        kit->update = told("back", R"(,"version":"1.1")");
        start();
        QTRY_COMPARE(state(), "back");
        QTRY_COMPARE(buttons(), QStringList({"ok", "install"}));
        up->press("ok");
        QCOMPARE(state(), "none");
        QCOMPARE(text(), "1.1 did not work here, so it is not offered again. Looked for today, 18:02.");
        QVERIFY(!up->asks());
        release("1.2");
        up->press("look");
        QTRY_COMPARE(title(), "OV DJ 1.2 is ready for OV DJ Engine");
    }
    void theAnswerSaysWhyWhenTheStateDoesNot() {
        // an older one is still ready there, so the state goes on saying that
        kit->update = told("ready", R"(,"version":"1.0.5")");
        release("1.1");
        web->answers["/update"] = QByteArray("HTTP/1.1 400 Bad Request\r\nContent-Length: 21\r\nConnection: close\r\n\r\n{\"error\":\"signature\"}");
        start();
        QTRY_COMPARE(title(), "OV DJ 1.1 is ready for OV DJ Engine");
        up->press("install");
        QTRY_COMPARE(title(), "That is not an update from OV DJ");
        QVERIFY(QDir(KitUpdate::folder()).entryList(QDir::Files).isEmpty()); // removed as soon as the answer is here, on Windows too
        up->press("ok");
        QCOMPARE(state(), "ready");
    }
    void aBoxGetsItEncryptedAndOnlyWithItsKey() { // #664
        kit->update = told("ready");
        release("1.1");
        kit->secure.setSslConfiguration(boxOf(One, OneKey));
        web->secure.setSslConfiguration(boxOf(Renewed, OneKey));
        QVERIFY(kit->secure.listen(QHostAddress::LocalHost));
        QVERIFY(web->secure.listen(QHostAddress::LocalHost));
        kit->says664 = QString(",\"secure\":{\"ovcp\":%1,\"web\":%2}").arg(kit->secure.serverPort()).arg(web->secure.serverPort());
        client->setElsewhere();
        start();
        QTRY_VERIFY(!client->key().isEmpty());
        QTRY_COMPARE(title(), "OV DJ 1.1 is ready for OV DJ Engine");
        // somebody else's port: not a word to it
        web->secure.setSslConfiguration(boxOf(Other, OtherKey));
        up->press("install");
        QTRY_COMPARE_WITH_TIMEOUT(title(), "The update was not sent", 15000);
        const auto sent = [this] { return web->heads.filter("/update"); };
        QCOMPARE(sent(), QStringList());
        // and its own
        web->secure.setSslConfiguration(boxOf(Renewed, OneKey));
        up->press("install");
        QTRY_COMPARE(sent().size(), 1);
        QCOMPARE(web->encrypted, sent());
        QTRY_COMPARE(web->body, file);
    }
    void aFileChosenByHand() {
        kit->update = told("none");
        web->answers["/latest"] = FakeWeb::http("{}", "404 Not Found");
        web->answers["/update"] = FakeWeb::http(R"({"ok":true})");
        start();
        QTRY_VERIFY(text().startsWith("The newest"));
        QFile f(dir.filePath("ovdj-kit-1.2.0.20270201-aarch64.ovdj-update"));
        QVERIFY(f.open(QIODevice::WriteOnly) && f.write(file) == file.size());
        f.close();
        up->send(QUrl::fromLocalFile(f.fileName()));
        QTRY_COMPARE(title(), "1.2.0.20270201 is on OV DJ Engine, and waits");
        QCOMPARE(web->body, file);
        up->send(QUrl::fromLocalFile(dir.filePath("gone.ovdj-update")));
        QTRY_VERIFY(QFile::exists(f.fileName())); // a file of theirs is never removed
    }
};

QTEST_GUILESS_MAIN(TestKitUpdate)
#include "tst_kitupdate.moc"
