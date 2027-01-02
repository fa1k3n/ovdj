// When the Engine does not answer (#1021, DC-203): others are looked for, one is used for now, and the one it had is gone back to.
#include "boxkeys.h"
#include "enginefinder.h"
#include "ovcpclient.h"

#include <QFile>
#include <QJsonDocument>
#include <QSignalSpy>
#include <QSslServer>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

/// An Engine as far as this needs it, in plain text or a box; `mute`: it takes the connection and never says a word.
class Engine : public QObject {
public:
    QSslServer box;
    QTcpServer plain;
    QTcpServer *server;
    bool mute = false;
    QString access = "full";
    QString channels = "{}";
    QStringList lines;
    QList<QTcpSocket *> all;

    explicit Engine(const char *key = nullptr, const char *certificate = nullptr) : server(key ? &box : &plain) {
        if (key) {
            QSslConfiguration c = QSslConfiguration::defaultConfiguration();
            c.setPrivateKey(QSslKey(QByteArray(key), QSsl::Ec));
            c.setLocalCertificate(QSslCertificate(QByteArray(certificate)));
            box.setSslConfiguration(c);
        }
        connect(server, &QTcpServer::pendingConnectionAvailable, this, [this] {
            while (QTcpSocket *s = server->nextPendingConnection()) {
                all << s;
                connect(s, &QTcpSocket::disconnected, this, [this, s] { all.removeAll(s), s->deleteLater(); });
                const auto read = [this, s] {
                    while (s->canReadLine())
                        answer(s, QString::fromUtf8(s->readLine()).trimmed());
                };
                connect(s, &QTcpSocket::readyRead, this, read);
                read();
            }
        });
        up();
    }
    ~Engine() override { // the sockets go with the server, after the lists here
        server->disconnect(this);
        for (QTcpSocket *s : all)
            s->disconnect(this);
    }
    void up(quint16 port = 0) { QVERIFY(server->listen(QHostAddress::LocalHost, port)); }
    void down() {
        server->close();
        for (QTcpSocket *s : QList(all))
            s->abort();
    }
    QString at() const { return QString("127.0.0.1:%1").arg(server->serverPort()); }
    void answer(QTcpSocket *s, const QString &line) {
        lines << line;
        if (mute)
            return;
        const QString id = line.section(' ', 1, 1), what = line.section(' ', 2, 2);
        const QString body = what == "HELLO" ? QString(access == "full" ? R"({"access":"full","role":"admin"})" : R"({"access":"none"})") : QString(R"({"seq":0,"rev":1,"channels":%1,"match":{}})").arg(channels);
        s->write((what == "HELLO" || what == "SUBSCRIBE" ? "RES " + id + " 201 " + what + " OK\r\n" + body + "\r\n" : "RES " + id + " 202 " + what + " OK\r\n").toUtf8());
    }
};

class TestEngineFinder : public QObject {
    Q_OBJECT
    static constexpr int Patience = 300, Every = 50;
    OvcpClient *client = nullptr;
    EngineFinder *finder = nullptr;
    bool heard = false;

    void begin(const QString &address, const QStringList &places, const QString &pairings = {}, int patience = Patience) {
        client = new OvcpClient;
        if (!pairings.isEmpty())
            client->setPairingFile(pairings);
        client->setAddress(address);
        finder = new EngineFinder(client, places, client, patience, Every);
        finder->setSounds([this] { return heard; });
        client->start();
    }
    QStringList names() const {
        QStringList out;
        for (const QVariant &v : finder->seen())
            out << v.toMap().value("name").toString();
        return out;
    }

private slots:
    void init() { heard = false; }
    void cleanup() { delete std::exchange(client, nullptr); }

    void itSaysSoAfterAWhileAndOffersTheOnesThatAnswer() {
        Engine silent, other, closed;
        silent.mute = true;
        const QString gone = closed.at();
        closed.down();
        begin(silent.at(), {gone, other.at(), silent.at()});
        QTRY_VERIFY(client->connected()); // it takes the connection, and still is not there
        QTest::qWait(Patience / 3);
        QVERIFY(!finder->unreached());
        QVERIFY(other.lines.isEmpty()); // nobody is asked while all may be well
        QTRY_VERIFY(finder->unreached());
        QCOMPARE(finder->at(), silent.at());
        QVERIFY(finder->here());
        QTRY_COMPARE(names(), QStringList{other.at()});
        QVERIFY(finder->seen().first().toMap().value("here").toBool());
        QCOMPARE(QSet<QString>(other.lines.cbegin(), other.lines.cend()), QSet<QString>{"REQ look PING"}); // and no more is said there
        other.down();
        QTRY_VERIFY(names().isEmpty());
        // it answers after all
        silent.mute = false;
        for (QTcpSocket *s : QList(silent.all))
            s->abort();
        QTRY_COMPARE_WITH_TIMEOUT(client->access(), "full", 10000);
        QVERIFY(!finder->unreached());
    }

    void oneThatAnswersIsNeverCalledAway() {
        Engine mine, other;
        constexpr int Longer = 1500; // than the half second before the client tries again
        begin(mine.at(), {other.at()}, {}, Longer);
        QSignalSpy changed(finder, &EngineFinder::changed);
        QTRY_COMPARE(client->access(), "full");
        // a short break is none either
        QTest::qWait(Longer + 100);
        for (QTcpSocket *s : QList(mine.all))
            s->abort();
        QTRY_VERIFY(!client->connected());
        QTRY_COMPARE(client->access(), "full");
        QVERIFY(!finder->unreached() && changed.isEmpty() && other.lines.isEmpty());
    }

    void theOtherIsForNowAndItGoesBackByItself() {
        Engine mine, other;
        const quint16 port = mine.server->serverPort();
        const QString home = mine.at();
        mine.down();
        begin(home, {other.at()});
        QTRY_COMPARE(finder->seen().size(), 1);
        QSignalSpy kept(finder, &EngineFinder::kept), toast(finder, &EngineFinder::toast);
        finder->use(other.at());
        QCOMPARE(client->address(), other.at());
        QCOMPARE(finder->home(), home);
        QTRY_COMPARE(client->access(), "full");
        QTest::qWait(3 * Every);
        QCOMPARE(client->address(), other.at());
        mine.up(port);
        QTRY_COMPARE(client->address(), home);
        QTRY_COMPARE(client->access(), "full");
        QCOMPARE(finder->home(), "");
        QCOMPARE(toast.size(), 1);
        QVERIFY(kept.isEmpty()); // the address kept was never another
        const qsizetype asked = other.lines.size();
        QTest::qWait(3 * Every);
        QCOMPARE(other.lines.size(), asked);
    }

    void onceMusicWasHeardItAsks() {
        Engine mine, other;
        const quint16 port = mine.server->serverPort();
        const QString home = mine.at();
        for (const bool back : {true, false}) {
            mine.down();
            heard = false;
            begin(home, {other.at()});
            QTRY_COMPARE(finder->seen().size(), 1);
            heard = true;
            finder->use(other.at());
            QTRY_VERIFY(!client->state().isEmpty());
            heard = false; // between two songs
            mine.up(port);
            QTRY_VERIFY(finder->homeAnswers());
            QTest::qWait(3 * Every);
            QCOMPARE(client->address(), other.at());
            QSignalSpy kept(finder, &EngineFinder::kept);
            if (back)
                finder->goHome();
            else
                finder->stay();
            QCOMPARE(client->address(), back ? home : other.at());
            QCOMPARE(kept.size(), back ? 0 : 1);
            QVERIFY(!finder->homeAnswers() && finder->home().isEmpty());
            cleanup();
        }
    }

    // the review of #1047: the one that went away was in the middle of a song, and the other never let this computer in
    void whatWasHeardOnTheOneThatWentAwayIsNotOfTheOther() {
        Engine mine, other;
        const quint16 port = mine.server->serverPort();
        const QString home = mine.at();
        other.access = "none";
        mine.down();
        begin(home, {other.at()});
        QTRY_COMPARE(finder->seen().size(), 1);
        heard = true; // as In-game has it until another has told what plays
        finder->use(other.at());
        QTRY_COMPARE(client->access(), "none");
        QTest::qWait(3 * Every);
        mine.up(port);
        QTRY_COMPARE(client->address(), home);
        QVERIFY(!finder->homeAnswers());
    }

    void aBoxIsKnownByItsKey() {
        Engine box(OneKey, One), stranger(OtherKey, Other), closed;
        const QString gone = closed.at(), key = OvcpClient::keyOf(QSslCertificate(QByteArray(One)).toDer());
        closed.down();
        for (Engine *e : {&box, &stranger}) { // at other addresses of this computer too
            e->down();
            QVERIFY(e->server->listen(QHostAddress::AnyIPv4));
        }
        QTemporaryDir dir;
        QFile f(dir.filePath("paired.json"));
        QVERIFY(f.open(QIODevice::WriteOnly));
        const auto known = [&](const Engine &e) { return QJsonObject{{"name", "desktop-x"}, {"token", "t"}, {"key", key}, {"secure", e.server->serverPort()}}; };
        f.write(QJsonDocument(QJsonObject{{"127.0.0.2:5270", known(box)}, {"127.0.0.4:5270", known(box)}, {"127.0.0.3:5270", known(stranger)}}).toJson());
        f.close();
        begin(gone, {}, f.fileName());
        // the same box at two addresses is one, and the other one is not the box it says it is
        QTRY_COMPARE(names(), QStringList{"127.0.0.2"});
        QTest::qWait(4 * Every);
        QCOMPARE(names(), QStringList{"127.0.0.2"});
        // and no more is said to it than a PING, and to the other one nothing
        QCOMPARE(QSet<QString>(box.lines.cbegin(), box.lines.cend()), QSet<QString>{"REQ look PING"});
        QVERIFY(stranger.lines.isEmpty());
    }

    void aBoxThatEncryptsAndSaysNothingIsNotBack() {
        Engine box(OneKey, One), other;
        box.mute = true;
        box.down();
        QVERIFY(box.server->listen(QHostAddress::AnyIPv4));
        QTemporaryDir dir;
        QFile f(dir.filePath("paired.json"));
        QVERIFY(f.open(QIODevice::WriteOnly));
        const QString key = OvcpClient::keyOf(QSslCertificate(QByteArray(One)).toDer()), home = "127.0.0.2:5270";
        f.write(QJsonDocument(QJsonObject{{home, QJsonObject{{"name", "desktop-x"}, {"token", "t"}, {"key", key}, {"secure", box.server->serverPort()}}}}).toJson());
        f.close();
        begin(home, {other.at()}, f.fileName());
        QTRY_COMPARE(names(), QStringList{other.at()});
        finder->use(other.at());
        QTRY_COMPARE(client->access(), "full");
        box.lines.clear();
        QTRY_VERIFY(box.lines.contains("REQ look PING"));
        QTest::qWait(6 * Every);
        QCOMPARE(client->address(), other.at());
        QVERIFY(!finder->homeAnswers());
        box.mute = false;
        for (QTcpSocket *s : QList(box.all)) // the one that was being waited for
            s->abort();
        QTRY_COMPARE_WITH_TIMEOUT(client->address(), home, 10000);
    }

    void cancelAtAPinKeepsTheAddressThatWasKept() {
        Engine mine, other, typed;
        const quint16 port = mine.server->serverPort();
        const QString home = mine.at();
        mine.access = typed.access = "none";
        mine.down();
        begin(home, {other.at()});
        QString stored = home; // as main.cpp has it
        const auto choose = [&](const QString &a) { stored = a, finder->chosen(a), client->setAddress(a); };
        connect(finder, &EngineFinder::kept, this, choose);
        QTRY_COMPARE(finder->seen().size(), 1);
        finder->use(other.at());
        QTRY_COMPARE(client->access(), "full");
        mine.up(port);
        QTRY_COMPARE(client->address(), home); // by itself, and it does not know this computer
        QTRY_COMPARE(client->access(), "none");
        QCOMPARE(client->before(), other.at());
        QVERIFY(finder->cancel(client->before()));
        QCOMPARE(std::pair(client->address(), stored), std::pair(other.at(), home));
        QTRY_VERIFY(finder->homeAnswers()); // it asks now, and does not go there and back for ever
        QTest::qWait(3 * Every);
        QCOMPARE(client->address(), other.at());
        // another is typed meanwhile, and it does not know this computer either
        QTRY_COMPARE(client->access(), "full");
        choose(typed.at());
        QTRY_COMPARE(client->access(), "none");
        QVERIFY(finder->cancel(client->before()));
        QCOMPARE(std::pair(client->address(), stored), std::pair(other.at(), home));
        QCOMPARE(finder->home(), home);
        // one that was chosen is stored again, as before
        QTRY_COMPARE(client->access(), "full");
        finder->stay();
        QCOMPARE(stored, other.at());
        choose(typed.at());
        QTRY_COMPARE(client->access(), "none");
        QVERIFY(!finder->cancel(client->before()));
        // the one for now does not know this computer: back to the one it had
        choose(other.at());
        QTRY_COMPARE(client->access(), "full");
        finder->use(typed.at());
        QTRY_COMPARE(client->access(), "none");
        QVERIFY(finder->cancel(client->before()));
        QCOMPARE(std::pair(client->address(), stored), std::pair(other.at(), other.at()));
    }

    // #1072: what let this computer in last is neither the one that is kept nor the one for now
    void cancelAtAPinGoesToTheKeptOneWhateverWasBefore() {
        Engine third, other;
        other.access = "none";
        QTcpServer nobody; // an address where nothing answers: it takes the connection and says nothing
        QVERIFY(nobody.listen(QHostAddress::LocalHost));
        const QString kept = QString("127.0.0.1:%1").arg(nobody.serverPort());
        begin(third.at(), {other.at()});
        QTRY_COMPARE(client->access(), "full");
        QString stored = third.at();
        const auto choose = [&](const QString &a) { stored = a, finder->chosen(a), client->setAddress(a); };
        connect(finder, &EngineFinder::kept, this, choose);
        choose(kept);
        QTRY_VERIFY(!finder->seen().isEmpty());
        finder->use(other.at());
        QTRY_COMPARE(client->access(), "none");
        QCOMPARE(client->before(), third.at());
        QVERIFY(finder->cancel(client->before()));
        QCOMPARE(std::pair(client->address(), stored), std::pair(kept, kept));
        QVERIFY(finder->home().isEmpty());
    }
};

QTEST_GUILESS_MAIN(TestEngineFinder)
#include "tst_enginefinder.moc"
