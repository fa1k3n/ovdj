// A portable kit's Wi-Fi and the guide of its first start (#641, DC-185) against a fake engine, which goes away when its network changes.
#include "kitnetwork.h"
#include "ovcpclient.h"
#include "settings.h"

#include <QJsonDocument>
#include <QJsonObject>
#include <QPointer>
#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

class FakeKit : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QPointer<QTcpSocket> sock;
    QStringList lines;
    QString access = "full", refuse;
    QJsonObject net{{"wifi", "own"}, {"own", "OV DJ"}, {"venue", QJsonValue()}, {"address", "10.42.0.1"}, {"country", "SE"}, {"new", true}, {"error", QJsonValue()}};

    FakeKit() {
        server.listen(QHostAddress::LocalHost);
        connect(&server, &QTcpServer::newConnection, this, [this] {
            sock = server.nextPendingConnection();
            connect(sock, &QTcpSocket::readyRead, this, [this] {
                while (sock && sock->canReadLine()) {
                    const QString line = QString::fromUtf8(sock->readLine()).trimmed(), cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
                    lines << cmd;
                    QString out = "202 " + name + " OK";
                    if (name == "HELLO")
                        out = QString("201 HELLO OK\r\n{\"access\":\"%1\"}").arg(access);
                    else if (cmd == "SUBSCRIBE")
                        out = "201 SUBSCRIBE OK\r\n" + QJsonDocument(QJsonObject{{"channels", QJsonObject()}, {"network", net}}).toJson(QJsonDocument::Compact);
                    else if (cmd == "NETWORK")
                        out = R"(201 NETWORK OK
{"wifi":"own","own":"OV DJ","password":"abcd2345"})";
                    else if (cmd == "NETWORK SCAN")
                        out = "201 NETWORK OK\r\n" R"([{"name":"Norrvik Arena","signal":88,"needs":"password"},{"name":"Guest","signal":50,"needs":"nothing"},{"name":"Staff","signal":20,"needs":"login"}])";
                    else if (name == "NETWORK" && !refuse.isEmpty())
                        out = refuse;
                    else if (name == "CLS" || name == "SESSION" || name == "STREAMING" || name == "MEDIA")
                        out = "200 " + name + " OK\r\n";
                    sock->write(("RES " + line.section(' ', 1, 1) + " " + out + "\r\n").toUtf8());
                }
            });
        });
    }
    ~FakeKit() override { gone(); }
    void gone() {
        if (sock) {
            sock->disconnect(this);
            sock->abort();
        }
    }
    void says(const QJsonObject &with) {
        for (auto i = with.begin(); i != with.end(); ++i)
            net[i.key()] = i.value();
        sock->write("101 NETWORK\r\n" + QJsonDocument(net).toJson(QJsonDocument::Compact) + "\r\n");
    }
    QString asked() const {
        for (auto i = lines.rbegin(); i != lines.rend(); ++i)
            if (i->startsWith("NETWORK OWN") || i->startsWith("NETWORK JOIN"))
                return *i;
        return {};
    }
};

class TestKitNetwork : public QObject {
    Q_OBJECT
    QTemporaryDir dir;
    FakeKit *kit = nullptr;
    OvcpClient *client = nullptr;
    Settings *settings = nullptr;
    KitNetwork *net = nullptr;

    void start() {
        delete net;
        net = new KitNetwork(client, settings);
        client->setAddress(QString("127.0.0.1:%1").arg(kit->server.serverPort()));
        client->start();
        QTRY_VERIFY(client->state().contains("channels"));
        QTRY_COMPARE(client->access(), kit->access);
    }

private slots:
    void initTestCase() { QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, dir.path()); }
    void init() {
        QFile::remove(dir.filePath("ovdj-desktop/desktop.ini"));
        kit = new FakeKit;
        client = new OvcpClient;
        settings = new Settings;
    }
    void cleanup() {
        delete std::exchange(net, nullptr);
        delete settings;
        delete client;
        delete kit;
    }

    void theGuideComesByItselfOnceNothingIsOverThePage() {
        start();
        QTest::qWait(50);
        QCOMPARE(net->guide(), ""); // music plays, or a game is on
        net->setMay(true);
        QCOMPARE(net->guide(), "ask");
        QCOMPARE(net->now().value("country").toString(), "SE");
        net->skip();
        QCOMPARE(net->guide(), "");
        kit->says({{"address", "10.42.0.2"}});
        QTest::qWait(100);
        QCOMPARE(net->guide(), ""); // this computer does not ask again
        net->openGuide();
        QCOMPARE(net->guide(), "ask"); // but it can be opened
        net->skip();
        kit->says({{"new", false}});
        QTRY_VERIFY(!settings->kitGuideSkipped());
        kit->says({{"new", true}}); // another kit, or this one made anew
        QTRY_COMPARE(net->guide(), "ask");
    }
    void itDoesNotCome_data() {
        QTest::addColumn<QString>("access");
        QTest::addColumn<bool>("isNew");
        QTest::newRow("a screen that looks only") << "readonly" << true;
        QTest::newRow("somebody has set it up") << "full" << false;
    }
    void itDoesNotCome() {
        QFETCH(QString, access);
        QFETCH(bool, isNew);
        kit->access = access;
        kit->net["new"] = isNew;
        start();
        net->setMay(true);
        QTest::qWait(100);
        QCOMPARE(net->guide(), "");
        QCOMPARE(net->on(), access == "full");
    }
    void aNetworkOfItsOwn() {
        start();
        net->setMay(true);
        net->own("Norrvik Music", "short", "NO");
        QCOMPARE(net->wrong(), "A password has 8 to 63 plain letters, digits and signs");
        net->own("a;b", "goal-horn-27", "NO");
        QCOMPARE(net->wrong(), "A name has 1 to 32 characters, and no ;");
        QCOMPARE(kit->asked(), "");
        QSignalSpy toast(net, &KitNetwork::toast);
        net->own(" Norrvik Music ", "goal-horn-27", "NO");
        QTRY_COMPARE(net->guide(), "join");
        QCOMPARE(kit->asked(), "NETWORK OWN \"Norrvik Music\" goal-horn-27 COUNTRY NO");
        QCOMPARE(net->to().value("password").toString(), "goal-horn-27");
        // what it says before it has moved ends nothing
        kit->says({{"country", "NO"}});
        QTest::qWait(50);
        QCOMPARE(net->guide(), "join");
        kit->net["own"] = "Norrvik Music";
        kit->net["new"] = false;
        kit->gone();
        QTRY_VERIFY(!client->connected());
        QVERIFY(net->on()); // the page stays
        net->again();
        QTRY_COMPARE(net->guide(), "");
        QVERIFY(net->to().isEmpty());
        QCOMPARE(toast.size(), 1);
    }
    /// Requirements: RP-226.
    void aPasswordThatIsGuessedFirst() {
        start();
        net->openGuide();
        kit->refuse = "403 NETWORK ERROR one of the first passwords that are guessed: choose another";
        net->own("Norrvik Music", "password1", "SE");
        QTRY_COMPARE(net->wrong(), "One of the first passwords that are guessed: choose another.");
        QCOMPARE(net->guide(), "ask");
    }
    void theVenuesAndAWrongPassword() {
        start();
        net->openGuide();
        net->look();
        QTRY_COMPARE(net->list().size(), 3);
        QCOMPARE(net->list()[2].toMap().value("says").toString(), "Needs a user name: not possible");
        net->join("Norrvik Arena", "", "password", "SE");
        QCOMPARE(net->wrong(), "A Wi-Fi password has at least 8 characters");
        net->join("Norrvik Arena", "wrong1234", "password", "SE");
        QTRY_COMPARE(net->guide(), "join");
        QCOMPARE(kit->asked(), "NETWORK JOIN \"Norrvik Arena\" wrong1234 COUNTRY SE");
        kit->says({{"wifi", "venue"}, {"venue", "Norrvik Arena"}, {"address", QJsonValue()}});
        kit->says({{"wifi", "own"}, {"venue", QJsonValue()}, {"address", "10.42.0.1"}, {"error", "the kit could not join Norrvik Arena"}});
        QTRY_COMPARE(net->guide(), "ask");
        QCOMPARE(net->wrong(), "The kit could not join Norrvik Arena.");
        net->join("Guest", "not used", "nothing", "SE");
        QTRY_COMPARE(net->guide(), "join");
        QCOMPARE(kit->asked(), "NETWORK JOIN Guest COUNTRY SE");
        kit->says({{"wifi", "venue"}, {"venue", "Guest"}, {"address", QJsonValue()}, {"error", QJsonValue()}});
        kit->says({{"address", "192.168.7.31"}, {"new", false}});
        QTRY_COMPARE(net->guide(), "");
        QCOMPARE(net->list()[0].toMap().value("name").toString(), "Guest"); // the one it is on comes first
        QVERIFY(net->list()[0].toMap().value("joined").toBool());
    }
    void anOlderEngineIsNotAskedForACountry() {
        kit->net.remove("country");
        kit->net.remove("new");
        start();
        net->setMay(true);
        QVERIFY(net->on());
        QCOMPARE(net->guide(), "");
        QVERIFY(!net->now().value("knowsCountry").toBool());
        net->own("Rink", "goal-horn-27", "SE");
        QTRY_COMPARE(kit->asked(), "NETWORK OWN Rink goal-horn-27");
    }
    void whenItIsRefusedOrAwayItIsSaid() {
        kit->refuse = "503 NETWORK FAILED the network is being changed already";
        start();
        net->openGuide();
        net->own("Rink", "goal-horn-27", "SE");
        QTRY_VERIFY(!net->wrong().isEmpty());
        QVERIFY(!net->busy());
        QCOMPARE(net->guide(), "ask");
        kit->gone();
        QTRY_VERIFY(!client->connected());
        net->own("Rink", "goal-horn-27", "SE");
        QCOMPARE(net->wrong(), "OV DJ Engine does not answer");
        QVERIFY(!net->busy());
    }
    void theCountriesAreByName() {
        kit->net["country"] = "JP"; // one that is not in the list, but the kit has it
        start();
        QStringList names, codes;
        for (const QVariant &c : net->countries()) {
            codes << c.toStringList()[0];
            names << c.toStringList()[1];
        }
        QVERIFY(codes.contains("JP") && codes.contains("SE"));
        QVERIFY(names.indexOf("Austria") < names.indexOf("Sweden"));
    }
};

QTEST_GUILESS_MAIN(TestKitNetwork)
#include "tst_kitnetwork.moc"
