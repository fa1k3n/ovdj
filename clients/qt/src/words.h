#pragma once
#include <QCoreApplication>

// The words of what is no QObject (#259): Words::tr("…"), one context in the catalogue.
class Words {
    Q_DECLARE_TR_FUNCTIONS(Words)
public:
    /// A bus's name; the two that default.toml comes with are said in the app's language (#910), one of the venue's own as it is.
    static QString bus(const QString &name) { return name == "Music" ? tr("Music") : name == "Effects" ? tr("Effects") : name; }
};
