// The Admin part of Setup (#232, DC-100, DC-101) against a fake server: who is an admin, the list saved, the check, a private session.
#include "ovcpadmin.h"
#include "ovcplink.h"
#include "ovcpclient.h"

#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

/// Answers as ovdj-engine does; `says` has what a command gets.
class FakeAdmin : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QPointer<QTcpSocket> sock;
    QStringList lines;
    bool admin = true;
    QString role; // empty: an engine from before the roles (#846)
    QMap<QString, QString> says;

    FakeAdmin() {
        server.listen(QHostAddress::LocalHost);
        connect(&server, &QTcpServer::newConnection, this, [this] {
            sock = server.nextPendingConnection();
            connect(sock, &QTcpSocket::readyRead, this, [this] {
                while (sock && sock->canReadLine())
                    answer(QString::fromUtf8(sock->readLine()).trimmed());
            });
        });
    }
    ~FakeAdmin() override {
        if (sock) {
            sock->disconnect(this);
            sock->abort();
        }
    }
    void push(const QString &t) { sock->write(t.toUtf8()); }
    void answer(const QString &line) {
        const QString res = "RES " + line.section(' ', 1, 1) + " ", cmd = line.section(' ', 2);
        lines << cmd;
        const QString name = cmd.section(' ', 0, 0);
        QString out;
        if (name == "HELLO")
            out = QString("201 HELLO OK\r\n{\"access\":\"full\"%1}").arg((admin ? ",\"admin\":true" : "") + (role.isEmpty() ? QString() : ",\"role\":\"" + role + "\""));
        else if (cmd == "SUBSCRIBE")
            out = R"(201 SUBSCRIBE OK)" "\r\n" R"({"channels":{},"session":{"name":null,"modified":false}})";
        else if (says.contains(cmd))
            out = says[cmd];
        else if (name == "PLAYLOG" && !admin)
            out = "503 PLAYLOG FAILED";
        else if (name == "CLS" || name == "SESSION" || name == "STREAMING")
            out = "200 " + name + " OK\r\n";
        else
            out = "401 " + name + " ERROR";
        push(res + out + "\r\n");
    }
};

class TestOvcpAdmin : public QObject {
    Q_OBJECT
    FakeAdmin *fake = nullptr;
    OvcpClient *client = nullptr;
    OvcpAdmin *admin = nullptr;

private slots:
    void init() {
        fake = new FakeAdmin;
        fake->says["PLAYLOG GAMES"] = "201 PLAYLOG OK\r\n"
            R"([{"game":37,"time":"2026-12-23T19:00:01.000+01:00","plays":58,"home":"Norrvik","away":"Hamnstad"},{"game":1,"time":"2026-12-19T18:00:00.000+01:00","plays":1,"session":"Training"}])";
        fake->says["PAIRED"] = "200 PAIRED OK\r\n"
            R"({"name":"Laptop","readonly":false,"admin":true})" "\r\n" "{\"name\":\"My \\\"phone\\\"\",\"readonly\":false}" "\r\n" R"({"name":"Board","readonly":true})" "\r\n";
        client = new OvcpClient;
        client->setLate(30000); // the server is in this program too: when a busy computer holds it up, neither is dead (#632)
        client->setName("admin-test");
        client->setAddress(QString("127.0.0.1:%1").arg(fake->server.serverPort()));
        admin = new OvcpAdmin(client);
    }
    void cleanup() {
        delete admin;
        delete client;
        delete fake;
    }
    void up() {
        client->start();
        QTRY_VERIFY(client->connected() && !client->state().isEmpty() && !admin->busy());
    }

    /// Requirements: DC-100.
    void anAdminSeesTheGamesAndTheScreens() {
        QVERIFY(!admin->on());
        up();
        QVERIFY(admin->on());
        QTest::qWait(50);
        QVERIFY(fake->lines.filter("PLAYLOG").isEmpty() && fake->lines.filter("PAIRED").isEmpty()); // not before the tab is opened
        admin->refresh();
        QTRY_COMPARE(admin->games().size(), 2);
        const QVariantMap g = admin->games()[0].toMap(), t = admin->games()[1].toMap();
        QCOMPARE(g["teams"].toString(), "Norrvik – Hamnstad");
        QCOMPARE(g["shown"].toString(), "23 Dec 2026");
        QCOMPARE(g["songs"].toInt(), 58);
        QCOMPARE(t["teams"].toString(), "Training");
    }

    /// Requirements: DC-100.
    void anotherScreenAsksForNothingAndHearsWhenItIsMadeOne() {
        fake->admin = false;
        up();
        QTest::qWait(50);
        QVERIFY(!admin->on());
        QVERIFY(fake->lines.filter("PLAYLOG").isEmpty() && fake->lines.filter("PAIRED").isEmpty());
        // Another screen's right says nothing of this one.
        fake->push("101 ADMIN\r\n{\"name\":\"Laptop\",\"admin\":true}\r\n");
        QTest::qWait(50);
        QVERIFY(fake->lines.filter("PLAYLOG").isEmpty());
        // Paired here as Booth, and made one, and no longer.
        QTemporaryDir dir;
        QFile f(dir.filePath("paired.json"));
        QVERIFY(f.open(QIODevice::WriteOnly));
        f.write(QString(R"({"%1":{"name":"Booth","token":"t"}})").arg(client->address()).toUtf8());
        f.close();
        client->setPairingFile(f.fileName());
        fake->admin = true;
        fake->says["PLAYLOG"] = "201 PLAYLOG OK\r\n{\"private\":false,\"entries\":2}";
        fake->push("101 ADMIN\r\n{\"name\":\"Booth\",\"admin\":true}\r\n");
        QTRY_VERIFY(admin->on());
        admin->refresh();
        QTRY_COMPARE(admin->games().size(), 2);
        fake->says["PLAYLOG"] = "503 PLAYLOG FAILED";
        fake->push("101 ADMIN\r\n{\"name\":\"Booth\",\"admin\":false}\r\n");
        QTRY_VERIFY(!admin->on());
        QVERIFY(admin->games().isEmpty());
    }

    /// Requirements: DC-100, DC-NEWROLE. What it may is asked for again when it has another role, as Engine alone knows.
    void anotherRoleCountsAtOnce() {
        fake->admin = false;
        fake->role = "volunteer";
        up();
        OvcpLink link(client);
        QVERIFY(link.limited() && !link.dj() && link.may("volunteer") && !admin->on());
        QCOMPARE(link.roleName(), "Volunteer");
        QTemporaryDir dir;
        QFile f(dir.filePath("paired.json"));
        QVERIFY(f.open(QIODevice::WriteOnly));
        f.write(QString(R"({"%1":{"name":"Booth","token":"t"}})").arg(client->address()).toUtf8());
        f.close();
        client->setPairingFile(f.fileName());
        fake->push("101 ROLE\r\n{\"name\":\"Laptop\",\"role\":\"admin\"}\r\n");
        fake->role = "dj";
        fake->push("101 ROLE\r\n{\"name\":\"Booth\",\"role\":\"dj\"}\r\n");
        QTRY_COMPARE(client->role(), "dj");
        QCOMPARE(fake->lines.filter("HELLO").size(), 2);
        QVERIFY(link.dj() && !link.admin() && !link.limited() && !admin->on());
        fake->admin = true;
        fake->role = "admin";
        fake->push("101 ROLE\r\n{\"name\":\"Booth\",\"role\":\"admin\"}\r\n");
        QTRY_VERIFY(admin->on() && link.admin());
        fake->admin = false;
        fake->role = "viewer";
        fake->push("101 ROLE\r\n{\"name\":\"Booth\",\"role\":\"viewer\"}\r\n");
        QTRY_VERIFY(link.limited() && !admin->on());
    }

    /// Requirements: DC-101.
    void savesWhatTheServerGivesAndSaysWhatIsMissing() {
        up();
        QTemporaryDir dir;
        const QString to = dir.filePath("songs.csv");
        fake->says["PLAYLOG EXPORT GAME 37 AS CSV"] = "201 PLAYLOG OK\r\n"
            R"({"name":"x","text":"Titel\r\nÅ\r\n","plays":58,"no_composer":11,"no_isrc":3,"no_end":1,"ok":true})";
        admin->save(37, "", "", "CSV", QUrl::fromLocalFile(to).toString());
        QTRY_VERIFY(!admin->saved().isEmpty());
        QFile f(to);
        QVERIFY(f.open(QIODevice::ReadOnly));
        QCOMPARE(QString::fromUtf8(f.readAll()), "Titel\r\nÅ\r\n");
        QVERIFY(admin->saved()["text"].toString().startsWith("Saved 58 songs: "));
        QVERIFY(admin->saved()["more"].toString().contains("11 of them have no composer"));
        QVERIFY(admin->saved()["more"].toString().contains("how long 1 of them was heard"));
        // days without songs: no file
        fake->says["PLAYLOG EXPORT FROM 2026-07-01 TO 2026-07-31 AS TEXT"] = "201 PLAYLOG OK\r\n" R"({"text":"","plays":0,"ok":true})";
        const QString none = dir.filePath("none.txt");
        admin->save(0, "2026-07-01", "2026-07-31", "TEXT", none);
        QTRY_VERIFY(admin->saved()["bad"].toBool());
        QVERIFY(!QFile::exists(none));
        // a place that cannot be written
        admin->save(37, "", "", "CSV", dir.filePath("no/such/folder.csv"));
        QTRY_VERIFY(admin->saved()["text"].toString().startsWith("Could not save it"));
        QCOMPARE(OvcpAdmin::fileName("2026-12-23", "CSV"), "Songs played 2026-12-23.csv");
        // a sponsor's own report, and which sponsors there are (#403)
        fake->says["PLAYLOG SPONSORS GAME 37"] = "201 PLAYLOG OK\r\n" R"([{"sponsor":"The Ice Bakery","plays":12,"heard":96000,"no_end":0},{"sponsor":"Åkes Bil","plays":1,"heard":0,"no_end":1}])";
        admin->sponsorsIn(37, "", "");
        QTRY_COMPARE(admin->sponsors().size(), 2);
        QCOMPARE(admin->sponsors()[0].toMap()["text"].toString(), "The Ice Bakery · 12 times");
        QCOMPARE(admin->sponsors()[1].toMap()["text"].toString(), "Åkes Bil · 1 time");
        fake->says["PLAYLOG EXPORT GAME 37 AS TEXT SPONSOR \"The Ice Bakery\" IN EN"] = "201 PLAYLOG OK\r\n" R"({"text":"SPONSOR REPORT\n","plays":12,"no_composer":12,"no_end":0,"ok":true})";
        const QString report = dir.filePath("report.txt");
        admin->saveSponsor("The Ice Bakery", 37, "", "", "TEXT", report);
        QTRY_VERIFY(admin->saved()["text"].toString().startsWith("Saved 12 times: "));
        QCOMPARE(admin->saved()["more"].toString(), ""); // STIM's composers are not the sponsor's
        QFile r(report);
        QVERIFY(r.open(QIODevice::ReadOnly) && r.readAll() == "SPONSOR REPORT\n");
        fake->says["PLAYLOG EXPORT AS CSV SPONSOR * IN EN"] = "201 PLAYLOG OK\r\n" R"({"text":"","plays":0,"ok":true})";
        admin->saveSponsor("", 0, "", "", "CSV", dir.filePath("all.csv"));
        QTRY_VERIFY(admin->saved()["bad"].toBool());
        QCOMPARE(OvcpAdmin::sponsorFile("A/B Bil", "2026-12-23", "CSV"), "Sponsor report A-B Bil 2026-12-23.csv");
        QVERIFY(OvcpAdmin::isDay("2026-12-31") && !OvcpAdmin::isDay("2026-02-30") && !OvcpAdmin::isDay("31 Dec"));
    }

    /// Requirements: DC-101.
    void saysWhetherTheListAndAnEarlierReportHold() {
        up();
        const QString sum(64, 'a');
        fake->says["PLAYLOG VERIFY"] = "201 PLAYLOG OK\r\n" R"({"ok":true,"entries":1240,"faults":[]})";
        fake->says["PLAYLOG VERIFY " + sum] = "201 PLAYLOG OK\r\n" R"({"ok":true,"entries":1240,"faults":[],"found":null})";
        admin->check("");
        QTRY_VERIFY(admin->checked()["text"].toString().contains("Nothing was changed"));
        QVERIFY(!admin->checked()["bad"].toBool());
        admin->check(" " + sum.toUpper() + " ");
        QTRY_VERIFY(admin->checked()["more"].toString().contains("does not hold"));
        QVERIFY(admin->checked()["bad"].toBool());
        // a report from before #442 has it in a sentence
        const auto asked = [&] { return admin->checked()["more"].toString().contains("does not hold"); };
        admin->check("");
        QTRY_VERIFY(!asked());
        admin->check("Spelloggens sista post: 263, kontrollsumma " + sum);
        QTRY_VERIFY(asked());
        admin->check(sum + "a");
        QVERIFY(admin->checked()["text"].toString().contains("not a check sum"));
        fake->says["PLAYLOG VERIFY"] = "201 PLAYLOG OK\r\n" R"({"ok":false,"entries":9,"faults":[{"entry":4,"what":"entry 4 was changed"}]})";
        admin->check("");
        QTRY_VERIFY(admin->checked()["more"].toString().contains("entry 4 was changed"));
        admin->check("abc");
        QVERIFY(admin->checked()["text"].toString().contains("not a check sum"));
    }

    /// Requirements: DC-101.
    void aPrivateSessionIsShownAndRefusedWhileASongPlays() {
        up();
        QSignalSpy no(admin, &OvcpAdmin::refused);
        fake->says["SESSION PRIVATE ON"] = "403 SESSION ERROR";
        admin->setClosed(true);
        QTRY_COMPARE(no.size(), 1);
        QVERIFY(!admin->closed());
        fake->push("101 SESSION\r\n{\"name\":null,\"modified\":false,\"private\":true}\r\n");
        QTRY_VERIFY(admin->closed());
        fake->push("101 SESSION\r\n{\"name\":null,\"modified\":false}\r\n");
        QTRY_VERIFY(!admin->closed());
    }
};

QTEST_GUILESS_MAIN(TestOvcpAdmin)
#include "tst_ovcpadmin.moc"
