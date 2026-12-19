// rinkdj-desktop: the Qt controller of rinkdj-engine.

#include "automation.h"
#include "spotifycatcher.h"
#include "engineclient.h"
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
    cli.addOptions({engineOpt, autoOpt});
    cli.process(app);

    QFontDatabase::addApplicationFont(":/fonts/Antonio.ttf");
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
    QObject::connect(&client, &EngineClient::spotifyChanged, &catcher, [&] { catcher.setActive(client.spotify().value("state").toString() == "login"); });
    QObject::connect(&catcher, &SpotifyCatcher::redirected, &client, [&](const QString &u) { client.spotifyCode(u); });
    if (cli.isSet(autoOpt))
        util.browser = false; // tests: never open a browser
    QObject::connect(&settings, &Settings::engineUrlChanged, &client, [&] { client.setUrl(QUrl(settings.engineUrl())); });

    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "Engine", &client);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "AppSettings", &settings);
    qmlRegisterSingletonInstance("RinkDJ.Core", 1, 0, "Util", &util);

    QQmlApplicationEngine qml;
    qml.addImageProvider("cover", new CoverProvider);
    qml.addImageProvider("photo", new PhotoProvider);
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
        if (!ok || !automation->listen(port)) {
            qCritical("--automation: cannot listen on 127.0.0.1:%s", qPrintable(cli.value(autoOpt)));
            return 2;
        }
        qInfo("automation: 127.0.0.1:%d", automation->port());
    }

    client.setUrl(QUrl(url));
    client.start();
    return app.exec();
}
