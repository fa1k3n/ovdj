// Who is let in, and Engine's password, in Setup (#763, #768, #770; DC-194, DC-195) against a fake engine.
#include "ovcpclient.h"
#include "paireddevices.h"

#include <QPointer>
#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTest>

class FakeEngine : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QPointer<QTcpSocket> sock;
    QStringList lines, devices, users;
    bool box = true, set = false;
    QString no; // the answer to the next KEEP or PASSWORD

    FakeEngine() {
        server.listen(QHostAddress::LocalHost);
        connect(&server, &QTcpServer::newConnection, this, [this] {
            sock = server.nextPendingConnection();
            connect(sock, &QTcpSocket::readyRead, this, [this] {
                while (sock && sock->canReadLine()) {
                    const QString line = QString::fromUtf8(sock->readLine()).trimmed(), cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
                    lines << cmd;
                    QString out = "202 " + name + " OK";
                    if (name == "HELLO")
                        out = "201 HELLO OK\r\n{\"access\":\"full\",\"role\":\"admin\"}";
                    else if (cmd == "SUBSCRIBE")
                        out = "201 SUBSCRIBE OK\r\n{\"channels\":{}}";
                    else if (cmd == "PASSWORD")
                        out = box ? QString("201 PASSWORD OK\r\n{\"set\":%1}").arg(set ? "true" : "false") : "501 PASSWORD FAILED";
                    else if (cmd == "PAIRED")
                        out = "200 PAIRED OK\r\n" + devices.join("\r\n") + "\r\n";
                    else if (cmd == "USER LIST")
                        out = "200 USER OK\r\n" + users.join("\r\n") + (users.isEmpty() ? "" : "\r\n");
                    else if ((name == "KEEP" || name == "USER" || name == "PASSWORD") && !no.isEmpty())
                        out = no;
                    else if (name == "CLS" || name == "SESSION" || name == "STREAMING" || name == "MEDIA")
                        out = "200 " + name + " OK\r\n";
                    sock->write(("RES " + line.section(' ', 1, 1) + " " + out + "\r\n").toUtf8());
                }
            });
        });
    }
    ~FakeEngine() override {
        if (sock) {
            sock->disconnect(this);
            sock->abort();
        }
    }
    void push(const QByteArray &event) { sock->write("101 " + event + "\r\n"); }
};

class TestPairedDevices : public QObject {
    Q_OBJECT
    FakeEngine *engine = nullptr;
    OvcpClient *client = nullptr;
    PairedDevices *paired = nullptr;

    void start(bool box) {
        engine = new FakeEngine;
        engine->box = box;
        client = new OvcpClient;
        paired = new PairedDevices(client);
        client->setAddress(QString("127.0.0.1:%1").arg(engine->server.serverPort()));
        client->start();
        QTRY_VERIFY(engine->lines.contains("PASSWORD"));
        QTRY_COMPARE(paired->lends(), box);
    }
    QStringList shown() const {
        QStringList l;
        for (const QVariant &v : paired->list()) {
            const QVariantMap d = v.toMap();
            l << QStringList{d["name"].toString(), d["where"].toString(), d["roleName"].toString(), d["left"].toString(), d["how"].toString(), d["lends"].toBool() ? "cog" : ""}.join('|');
        }
        return l;
    }

private slots:
    void cleanup() {
        delete paired;
        delete client;
        delete engine;
    }

    // Requirements: DC-194
    void each_device_says_how_it_came_and_for_how_long() {
        start(true);
        QVERIFY(!engine->lines.contains("PAIRED")); // nobody looks
        engine->devices = {R"({"name":"iPhone 2","role":"volunteer","connected":true,"left":0,"way":"pin"})",
                           R"({"name":"Desk","role":"admin","connected":true,"left":null,"way":"password"})",
                           R"({"name":"iPhone","role":"volunteer","connected":true,"left":15000,"way":"code","by":"Desk"})",
                           R"({"name":"Board","role":"viewer","connected":false,"left":3840,"way":"pin","away":1190})",
                           R"({"name":"Booth","role":"dj","connected":false,"left":null,"way":"pin"})"};
        paired->setOpen(true);
        const QStringList want{"Board|Last here 20 min ago|Viewer|1 h 4 min left|PIN|cog", "Booth|Not connected|DJ|Stays|PIN|", "Desk|Connected|Admin|Stays|Engine password|",
                               "iPhone|Connected|Volunteer|4 h 10 min left|QR code, from Desk|cog", "iPhone 2|Connected|Volunteer|Until it disconnects|Its 6 hours are over|cog"};
        QTRY_COMPARE(shown(), want);
        // somebody comes or goes, or is kept
        engine->devices.removeLast();
        engine->push("UNPAIRED\r\n{\"name\":\"Booth\",\"why\":\"time\"}");
        QTRY_COMPARE(shown(), QStringList({want[0], want[2], want[3], want[4]}));
    }

    // Requirements: DC-194
    void keep_and_forget_are_sent_and_a_refusal_is_said() {
        start(true);
        paired->setOpen(true);
        QSignalSpy said(paired, &PairedDevices::toast);
        paired->keep("DJ's iPad", true);
        paired->keep("Phone", false);
        paired->forget("Phone");
        QTRY_VERIFY(engine->lines.contains("UNPAIR \"Phone\"") || engine->lines.contains("UNPAIR Phone"));
        QVERIFY(engine->lines.filter(QRegularExpression("^KEEP .*iPad.* ON$")).size() == 1);
        QVERIFY(engine->lines.filter(QRegularExpression("^KEEP .*Phone.* OFF$")).size() == 1);
        QCOMPARE(said.size(), 0);
        engine->no = R"(403 KEEP ERROR {"id":"refused.admin_is_kept","text":"a DJ and an Admin always stay","values":{}})";
        paired->keep("Phone", true);
        QTRY_COMPARE(said.size(), 1);
        QVERIFY(said[0][0].toString().contains(" DJ and an Admin always stay"));
    }

    // Requirements: DC-196
    void another_role_is_sent_and_heard() {
        start(true);
        QCOMPARE(paired->roles().size(), 4);
        engine->devices = {R"({"name":"iPhone","role":"volunteer","connected":true,"left":60,"way":"pin"})"};
        paired->setOpen(true);
        QTRY_COMPARE(shown(), QStringList{"iPhone|Connected|Volunteer|1 min left|PIN|cog"});
        paired->setRole("iPhone", "dj");
        QTRY_VERIFY(engine->lines.filter(QRegularExpression("^ROLE \"?iPhone\"? DJ$")).size() == 1);
        engine->devices = {R"({"name":"iPhone","role":"dj","connected":true,"left":null,"way":"pin"})"};
        engine->push("ROLE\r\n{\"name\":\"iPhone\",\"role\":\"dj\"}");
        QTRY_COMPARE(shown(), QStringList{"iPhone|Connected|DJ|Stays|PIN|"});
    }

    // Requirements: DC-194
    void an_ordinary_computer_has_a_list_with_forget_alone() {
        start(false);
        engine->devices = {R"({"name":"Tablet","role":"dj","connected":true})"};
        paired->setOpen(true);
        QTRY_COMPARE(shown(), QStringList{"Tablet|Connected|DJ|Stays||"});
    }

    // Requirements: DC-196
    void users_are_listed_with_the_engine_passwords_first() {
        start(true);
        engine->devices = {R"({"name":"Desk","role":"admin","connected":true,"left":null,"way":"password"})",
                           R"({"name":"Booth","role":"dj","connected":true,"left":null,"way":"password","user":"Kim"})"};
        engine->users = {R"({"name":"Kim","role":"dj","devices":["Booth","Home"],"connected":true,"last_seen":1767000000})",
                         R"({"name":"Robin","role":"volunteer","devices":[],"connected":false,"last_seen":null})"};
        paired->setOpen(true);
        const auto users = [&] {
            QStringList l;
            for (const QVariant &v : paired->users()) {
                const QVariantMap u = v.toMap();
                l << QStringList{u["name"].toString(), u["where"].toString(), u["roleName"].toString(), u["count"].toString(), u["devices"].toString()}.join('|');
            }
            return l;
        };
        const QStringList named{"Kim|Here now|DJ|2 computers|Booth, Home", "Robin|Has not logged in yet|Volunteer|No computer|"};
        QTRY_COMPARE(users(), named); // there is no engine password
        QTRY_COMPARE(shown(), QStringList({"Booth|In use by Kim|DJ|Stays|Password, as Kim|", "Desk|Connected|Admin|Stays|Engine password|"}));
        engine->push("PASSWORD\r\n{\"set\":true}");
        QTRY_COMPARE(users(), QStringList{"Admin|Here now|Admin|1 computer|Desk"} + named);
        engine->users.removeLast();
        engine->push("USER\r\n{}");
        QTRY_COMPARE(users().size(), 2);
    }

    // Requirements: DC-196
    void a_user_is_changed_and_no_password_is_shown_in_the_terminal() {
        start(true);
        paired->setOpen(true);
        QStringList sent;
        connect(client, &OvcpClient::sentLine, this, [&](const QString &l) { sent << l; });
        QSignalSpy kept(paired, &PairedDevices::passwordKept);
        paired->addUser("  ", "dj", "rink kiosk 88");
        QVERIFY(!paired->wrong().isEmpty() && !paired->busy());
        paired->addUser("Kim B", "dj", "short");
        QVERIFY(paired->wrong().contains("at least 8"));
        paired->addUser(" Kim B ", "dj", "rink kiosk 88");
        QTRY_COMPARE(kept.size(), 1);
        paired->setUserPassword("Kim B", "rink kiosk 89");
        QTRY_COMPARE(kept.size(), 2);
        paired->setUserPassword("Kim B", "rink kiosk 90", "rink kiosk 89");
        QTRY_COMPARE(kept.size(), 3);
        paired->setUserRole("Kim B", "viewer");
        paired->logOut("Kim B");
        paired->removeUser("Kim B");
        const QStringList want{"USER ADD \"Kim B\" DJ \"rink kiosk 88\"", "USER PASSWORD \"Kim B\" \"rink kiosk 89\"", "USER PASSWORD \"Kim B\" \"rink kiosk 90\" \"rink kiosk 89\"",
                               "USER ROLE \"Kim B\" VIEWER", "USER LOGOUT \"Kim B\"", "USER REMOVE \"Kim B\""};
        QTRY_VERIFY(engine->lines.contains(want.last()));
        for (const QString &l : want)
            QVERIFY2(engine->lines.contains(l), qPrintable(l));
        for (const char *typed : {"user  add Kim DJ \"rink kiosk 88\"", "USER PASSWORD Kim \"rink kiosk 88\" \"rink kiosk 87\"", "PAIR PASSWORD \"rink kiosk 88\" Desk USER Kim"})
            client->request(typed, nullptr);
        QVERIFY(sent.filter("kiosk").isEmpty() && !sent.filter("USER LOGOUT").isEmpty());
        engine->no = R"(403 USER ERROR {"id":"refused.user_taken","text":"another user has that name","values":{}})";
        paired->addUser("Kim", "dj", "rink kiosk 88");
        QTRY_VERIFY(paired->wrong().contains("nother user has that name"));
    }

    // Requirements: DC-195
    void the_password_is_set_and_never_shown_in_the_terminal() {
        start(true);
        QStringList sent;
        connect(client, &OvcpClient::sentLine, this, [&](const QString &l) { sent << l; });
        QSignalSpy kept(paired, &PairedDevices::passwordKept);
        paired->setPassword("short");
        QVERIFY(!paired->wrong().isEmpty() && !paired->busy() && sent.isEmpty());
        engine->no = R"(403 PASSWORD ERROR {"id":"refused.password_guessed","text":"one of the first passwords that are guessed: choose another","values":{}})";
        paired->setPassword("password");
        QTRY_VERIFY(paired->wrong().contains("choose another"));
        engine->no.clear();
        paired->setPassword("rink kiosk 88");
        QTRY_COMPARE(kept.size(), 1);
        QVERIFY(paired->hasPassword() && paired->wrong().isEmpty());
        QVERIFY(engine->lines.contains("PASSWORD \"rink kiosk 88\""));
        QVERIFY(sent.size() >= 2 && sent.filter("kiosk").isEmpty() && sent.filter("password").isEmpty());
        // typed in the terminal, with what Engine takes between the words
        for (const char *typed : {"PASSWORD  \"rink kiosk 88\"", "password\t\"rink kiosk 88\"", " PASSWORD \"rink kiosk 88\"", "PAIR  PASSWORD \"rink kiosk 88\" Desk"})
            client->request(typed, nullptr);
        QVERIFY(sent.filter("kiosk").isEmpty());
        client->request("PASSWORD NONE", nullptr);
        QVERIFY(sent.last().contains("PASSWORD NONE"));
        engine->push("PASSWORD\r\n{\"set\":false}");
        QTRY_VERIFY(!paired->hasPassword());
    }
};

QTEST_GUILESS_MAIN(TestPairedDevices)
#include "tst_paireddevices.moc"
