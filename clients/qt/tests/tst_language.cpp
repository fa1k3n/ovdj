#include "language.h"
#include "rcprules.h"

#include <QFile>
#include <QLocale>
#include <QRegularExpression>
#include <QTest>
#include <QXmlStreamReader>

// DC-110: the language of the texts, and that the catalogue has them all
class TestLanguage : public QObject {
    Q_OBJECT
private slots:
    void whichOne_data() {
        QTest::addColumn<QString>("choice");
        QTest::addColumn<QStringList>("computer");
        QTest::addColumn<QString>("is");
        QTest::newRow("the computer's") << "" << QStringList{"sv-SE", "en-US"} << "sv";
        QTest::newRow("the first it has") << "" << QStringList{"fi-FI", "sv-FI", "en"} << "sv";
        QTest::newRow("none of them") << "" << QStringList{"fi-FI", "de"} << "en";
        QTest::newRow("no language") << "" << QStringList{"C"} << "en";
        QTest::newRow("chosen") << "en" << QStringList{"sv-SE"} << "en";
        QTest::newRow("chosen, and unknown") << "xx" << QStringList{"sv_SE"} << "sv";
    }
    void whichOne() {
        QFETCH(QString, choice);
        QFETCH(QStringList, computer);
        QTEST(Language::of(choice, computer), "is");
    }

    void switches() {
        Language l;
        const QString english = RcpRules::title("spotify:track:1");
        QVERIFY2(l.use("sv"), "the Swedish texts are not built in");
        QCOMPARE(l.now(), "sv");
        QCOMPARE(QLocale().language(), QLocale::Swedish);
        QVERIFY(RcpRules::title("spotify:track:1") != english);
        QVERIFY(l.use("en"));
        QCOMPARE(RcpRules::title("spotify:track:1"), english);
    }

    // every text has its Swedish, with the same places for values
    void complete() {
        QFile f(FIXTURES "/../../i18n/ovdj_sv.ts");
        QVERIFY(f.open(QIODevice::ReadOnly));
        QXmlStreamReader x(&f);
        QString source;
        int n = 0;
        const auto places = [](const QString &s) {
            QStringList l;
            for (auto i = QRegularExpression("%\\d").globalMatch(s); i.hasNext();)
                l << i.next().captured();
            l.sort();
            return l;
        };
        while (!x.atEnd()) {
            x.readNext();
            if (x.isStartElement() && x.name() == u"source")
                source = x.readElementText();
            else if (x.isStartElement() && x.name() == u"translation") {
                const bool unfinished = x.attributes().hasAttribute("type");
                const QString text = x.readElementText();
                QVERIFY2(!unfinished && !text.isEmpty(), qPrintable("no Swedish for: " + source));
                QVERIFY2(places(text) == places(source), qPrintable("other values in: " + text));
                ++n;
            }
        }
        QVERIFY(!x.hasError());
        QVERIFY(n > 800);
    }
};

QTEST_GUILESS_MAIN(TestLanguage)
#include "tst_language.moc"
