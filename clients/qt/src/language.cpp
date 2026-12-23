#include "language.h"

#include <QCoreApplication>
#include <QLocale>
#include <QRegularExpression>

QString Language::of(const QString &choice, const QStringList &computer) {
    if (all().contains(choice))
        return choice;
    for (const QString &c : computer)
        if (const QString l = c.section(QRegularExpression("[-_]"), 0, 0).toLower(); all().contains(l))
            return l;
    return "en";
}

bool Language::use(const QString &choice) {
    const QLocale computer = QLocale::system();
    m_now = of(choice, computer.uiLanguages());
    QCoreApplication::removeTranslator(&m_texts);
    const bool ok = m_now == "en" || (m_texts.load(":/i18n/ovdj_" + m_now + ".qm") && QCoreApplication::installTranslator(&m_texts));
    if (!ok)
        m_now = "en";
    QLocale::setDefault(computer.name().startsWith(m_now + '_') ? computer : QLocale(m_now));
    emit changed();
    return ok;
}
