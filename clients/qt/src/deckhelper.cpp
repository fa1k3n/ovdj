#include "deckhelper.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonDocument>
#include <QSaveFile>
#include <QStandardPaths>

namespace {
const QStringList Skins{"lcars", "solarized-dark", "solarized-light"};
constexpr int RestartMs = 2000;
}

DeckHelper::DeckHelper(QObject *parent) : QObject(parent) {
    m_program = findProgram();
    m_config = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + "/rinkdj/deck.json";
    m_restart.setSingleShot(true);
    m_restart.setInterval(RestartMs);
    connect(&m_restart, &QTimer::timeout, this, &DeckHelper::start);
    // its log goes to ours; its stdout is the status lines
    m_proc.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    connect(&m_proc, &QProcess::readyReadStandardOutput, this, &DeckHelper::readLines);
    connect(&m_proc, &QProcess::started, this, [this] {
        m_error.clear();
        emit changed();
    });
    connect(&m_proc, &QProcess::errorOccurred, this, [this](QProcess::ProcessError e) {
        if (e == QProcess::FailedToStart) {
            m_error = tr("Cannot start %1").arg(m_program.isEmpty() ? QStringLiteral("rinkdj-deck") : m_program);
            emit changed();
        }
    });
    connect(&m_proc, &QProcess::finished, this, [this](int code, QProcess::ExitStatus) {
        m_rcp = m_deck = false;
        if (m_enabled && !m_stopping) {
            // it stopped by itself: start it again in a moment
            qWarning("rinkdj-deck stopped (exit %d); starting it again", code);
            m_error = tr("The Stream Deck helper stopped; starting it again");
            m_restart.start();
        }
        emit changed();
    });
}

DeckHelper::~DeckHelper() {
    stop();
}

QString DeckHelper::findProgram() {
    const QString env = qEnvironmentVariable("RINKDJ_DECK");
    if (!env.isEmpty())
        return env;
    const QString beside = QCoreApplication::applicationDirPath() + "/rinkdj-deck";
    if (QFileInfo(beside).isExecutable())
        return beside;
    return QStandardPaths::findExecutable("rinkdj-deck");
}

void DeckHelper::setRcpAddress(const QString &address) {
    const QString a = address.trimmed() == "off" ? QString() : address.trimmed();
    if (a == m_rcpAddress)
        return;
    m_rcpAddress = a;
    if (running()) {
        // to the new server: start again
        stop();
        if (m_enabled)
            start();
    }
}

void DeckHelper::setConfigFile(const QString &file) {
    m_config = file;
    emit configChanged();
}

void DeckHelper::setEnabled(bool on) {
    if (on == m_enabled)
        return;
    m_enabled = on;
    if (on)
        start();
    else
        stop();
    emit changed();
}

void DeckHelper::start() {
    if (!m_enabled || running())
        return;
    if (m_rcpAddress.isEmpty()) {
        m_error = tr("No RCP server is set");
        emit changed();
        return;
    }
    if (m_program.isEmpty()) {
        m_error = tr("rinkdj-deck is not installed");
        emit changed();
        return;
    }
    m_stopping = false;
    m_rcp = m_deck = false;
    // stdin stays open: when this app goes away, however it goes, the helper sees it close and stops too
    m_proc.start(m_program, {"--rcp", m_rcpAddress, "--config", m_config, "--exit-with-stdin"});
    emit changed();
}

void DeckHelper::stop() {
    m_restart.stop();
    if (m_proc.state() == QProcess::NotRunning)
        return;
    m_stopping = true;
    m_proc.terminate();
    if (!m_proc.waitForFinished(3000)) {
        m_proc.kill();
        m_proc.waitForFinished(1000);
    }
    m_stopping = false;
    m_rcp = m_deck = false;
    emit changed();
}

void DeckHelper::readLines() {
    bool any = false;
    while (m_proc.canReadLine()) {
        const QString l = QString::fromUtf8(m_proc.readLine()).trimmed();
        const bool on = l.endsWith(" connected");
        if (l.startsWith("rcp "))
            m_rcp = on;
        else if (l.startsWith("deck "))
            m_deck = on;
        else
            continue;
        any = true;
    }
    if (any)
        emit changed();
}

QJsonObject DeckHelper::readConfig() const {
    QFile f(m_config);
    if (!f.open(QIODevice::ReadOnly))
        return {};
    return QJsonDocument::fromJson(f.readAll()).object();
}

void DeckHelper::writeConfig(const QString &key, const QJsonValue &value) {
    QJsonObject o = readConfig();
    if (o.value(key) == value)
        return;
    o[key] = value;
    QDir().mkpath(QFileInfo(m_config).path());
    QSaveFile f(m_config);
    if (!f.open(QIODevice::WriteOnly)) {
        qWarning("cannot write %s", qPrintable(m_config));
        return;
    }
    f.write(QJsonDocument(o).toJson());
    f.commit();
    emit configChanged();
}

QString DeckHelper::skin() const {
    const QString s = readConfig().value("skin").toString();
    return Skins.contains(s) ? s : QStringLiteral("lcars");
}

void DeckHelper::setSkin(const QString &skin) {
    if (Skins.contains(skin))
        writeConfig("skin", skin);
}

int DeckHelper::brightness() const {
    return readConfig().value("brightness").toInt(70);
}

void DeckHelper::setBrightness(int value) {
    writeConfig("brightness", qBound(0, value, 100));
}
