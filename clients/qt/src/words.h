#pragma once
#include <QCoreApplication>

// The words of what is no QObject (#259): Words::tr("…"), one context in the catalogue.
class Words {
    Q_DECLARE_TR_FUNCTIONS(Words)
};
