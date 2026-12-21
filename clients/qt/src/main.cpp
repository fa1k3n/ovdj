// rinkdj-desktop: the Qt controller of rinkdj-engine.

#include "automation.h"
#include "deckhelper.h"
#include "spotifycatcher.h"
#include "engineclient.h"
#include "rcpclient.h"
#include "rcpcompleter.h"
#include "rcpart.h"
#include "rcpgame.h"
#include "rcpgametypes.h"
#include "rcpviews.h"
#include "keyedmodel.h"
#include "rcplog.h"
#include "images.h"
#include "settings.h"
#include "util.h"

#include <QCommandLineParser>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQuickStyle>
#include <QQuickWindow>

int main(int argc, char **argv) {
    QGuiApplication app(argc, argv);
    app.setOrganizationName("rinkdj");
    app.setApplicationName("desktop");
    app.setApplicationDisplayName("RinkDJ");
    app.setApplicationVersion(PROJECT_VERSION_STRING);
    app.setWindowIcon(QIcon(":/assets/rinkdj-256.png"));

    QCommandLineParser cli;
    cli.setApplicationDescription("RinkDJ: the desktop controller of rinkdj-engine");
    cli.addHelpOption();
    cli.addVersionOption();
    QCommandLineOption engineOpt("engine", "The engine to connect to, for this run only (host, host:port or ws:// URL).", "url");
    QCommandLineOption autoOpt("automation", "Let tests drive the client from 127.0.0.1 on this port.", "port");
    QCommandLineOption rcpOpt("rcp", "The RCP server, for this run only (host or host:port; off for none). With one, In-game is the RCP screen.", "address");
    QCommandLineOption termOpt("rcp-terminal", "Open the RCP terminal at start.");
    termOpt.setFlags(QCommandLineOption::HiddenFromHelp); // hidden, as the terminal is (DC-17)
    cli.addOptions({engineOpt, autoOpt, rcpOpt, termOpt});
    cli.process(app);

    QFontDatabase::addApplicationFont(":/fonts/Antonio.ttf");
    for (const char *w : {"Regular", "Medium", "SemiBold", "Bold"})
        QFontDatabase::addApplicationFont(QString(":/rcp/fonts/Barlow-%1.ttf").arg(w));
    QQuickStyle::setStyle("Basic");

    Settings settings;
    EngineClient client;
    Util util;
    QString url = settings.engineUrl();
    if (cli.isSet(engineOpt)) {
        url = Settings::normalizeUrl(cli.value(engineOpt));
        if (url.isEmpty()) {
            qCritical("--engine: not an engine address: %s", qPrintable(cli.value(engineOpt)));
            return 2;
        }
    }
    // the browser comes back from the Spotify sign in to 127.0.0.1:8898: pass it on to the engine (SP-03)
    SpotifyCatcher catcher;
    if (cli.isSet(autoOpt))
        util.browser = false; // tests: never open a browser
    QObject::connect(&settings, &Settings::engineUrlChanged, &client, [&] { client.setUrl(QUrl(settings.engineUrl())); });

    // the app's one RCP connection (DC-16), the log of its lines and the completion of the hidden terminal (DC-17 to DC-20)
    RcpClient rcp;
    RcpLog rcpLog;
    rcpLog.attach(&rcp);
    RcpLogView rcpView(&rcpLog);
    RcpCompleter completer(&rcp);
    QString rcpAddress = settings.rcpAddress();
    bool rcpConfigured = settings.rcpConfigured();
    if (cli.isSet(rcpOpt)) {
        rcpAddress = cli.value(rcpOpt).trimmed();
        rcpConfigured = rcpAddress != "off";
        if (rcpConfigured && !RcpClient::parseAddress(rcpAddress)) {
            qCritical("--rcp: not an RCP server address: %s", qPrintable(rcpAddress));
            return 2;
        }
    } else if (rcpAddress != "off" && !RcpClient::parseAddress(rcpAddress)) {
        rcpAddress = Settings::DefaultRcp;
    }
    rcp.setAddress(rcpAddress);
    if (!settings.rcpName().isEmpty())
        rcp.setName(settings.rcpName());
    // In-game on RCP (#14) when an RCP server is configured; else the engine's In-game
    RcpGame rcpGame(&rcp, rcpConfigured);
    // the other views on RCP (#23) and Settings › Game type (#49, #65)
    RcpViews rcpViews(&rcp, &rcpGame);
    RcpGameTypes gameTypes(&rcp, &rcpGame);
    if (rcpConfigured) {
        // the Spotify sign in through the RCP server (SP-03 on RCP): the browser's address goes to it
        QObject::connect(&rcpViews, &RcpViews::changed, &catcher, [&] { catcher.setActive(rcpViews.spotify().value("state").toString() == "login"); });
        QObject::connect(&catcher, &SpotifyCatcher::redirected, &rcpViews, [&](const QString &u) { rcpViews.spotifyCode(u); });
        QObject::connect(&rcpViews, &RcpViews::openLogin, &util, [&](const QString &u) { util.openUrl(u); });
    } else {
        QObject::connect(&client, &EngineClient::spotifyChanged, &catcher, [&] { catcher.setActive(client.spotify().value("state").toString() == "login"); });
        QObject::connect(&catcher, &SpotifyCatcher::redirected, &client, [&](const QString &u) { client.spotifyCode(u); });
    }

    // the Stream Deck helper, an RCP client of the same server, when the setting is on (SD-11, SD-12)
    DeckHelper deck;
    deck.setRcpAddress(rcpAddress);
    QObject::connect(&settings, &Settings::deckChanged, &deck, [&] { deck.setEnabled(settings.deck()); });
    QObject::connect(&app, &QCoreApplication::aboutToQuit, &deck, &DeckHelper::stop);
    // Settings › Server: another RCP server, for the app and the Stream Deck helper
    QObject::connect(&settings, &Settings::rcpAddressChanged, &rcp, [&] {
        rcp.setAddress(settings.rcpAddress());
        deck.setRcpAddress(settings.rcpAddress());
    });

    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "Engine", &client);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "AppSettings", &settings);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "Util", &util);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "Rcp", &rcp);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "DeckHelper", &deck);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "RcpLog", &rcpView);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "RcpCompletion", &completer);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "RcpGame", &rcpGame);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "RcpViews", &rcpViews);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "GameTypes", &gameTypes);
    qmlRegisterUncreatableType<KeyedModel>("RinkDJ.Core", 1, 0, "KeyedModel", "made by RcpGame");

    QQmlApplicationEngine qml;
    qml.addImageProvider("cover", new CoverProvider);
    qml.addImageProvider("photo", new PhotoProvider);
    qml.addImageProvider("rcpart", new RcpArtProvider);
    qml.addImageProvider("rcpcrest", new RcpCrestProvider);
    qml.addImageProvider("rcpbg", new RcpBackgroundProvider);
    qml.loadFromModule("RinkDJ", "Main");
    if (qml.rootObjects().isEmpty())
        return 1;
    auto *window = qobject_cast<QQuickWindow *>(qml.rootObjects().first());

    std::unique_ptr<Automation> automation;
    if (cli.isSet(autoOpt)) {
        bool ok = false;
        const quint16 port = cli.value(autoOpt).toUShort(&ok);
        automation = std::make_unique<Automation>(window, &client, &settings);
        automation->util = &util;
        automation->rcp = &rcp;
        automation->rcpLog = &rcpView;
        automation->deck = &deck;
        if (!ok || !automation->listen(port)) {
            qCritical("--automation: cannot listen on 127.0.0.1:%s", qPrintable(cli.value(autoOpt)));
            return 2;
        }
        qInfo("automation: 127.0.0.1:%d", automation->port());
    }

    client.setUrl(QUrl(url));
    client.start();
    if (rcpAddress != "off")
        rcp.start();
    deck.setEnabled(settings.deck());
    if (cli.isSet(termOpt))
        QMetaObject::invokeMethod(window, "toggleTerminal");
    return app.exec();
}
