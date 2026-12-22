// SPDX-License-Identifier: GPL-3.0-or-later
#include "web_bridge.h"

#include <atomic>

namespace {
std::atomic<bool> g_adblock{true};
std::atomic<int32_t> g_blocked{0};
} // namespace

void web_set_adblock(bool on)
{
    g_adblock.store(on);
}

int32_t web_blocked_count()
{
    return g_blocked.load();
}

#ifdef NECTARLINK_WEBENGINE

#include <QtCore/QByteArray>
#include <QtCore/QObject>
#include <QtCore/QSet>
#include <QtCore/QString>
#include <QtCore/QStringList>
#include <QtCore/QUrl>
#include <QtWebEngineCore/QWebEngineUrlRequestInfo>
#include <QtWebEngineCore/QWebEngineUrlRequestInterceptor>
#include <QtWebEngineQuick/QQuickWebEngineDownloadRequest>
#include <QtWebEngineQuick/QQuickWebEngineProfile>
#include <QtWebEngineQuick/QtWebEngineQuick>

namespace {

// Hosts that only serve ads or trackers. A request to the host or any of its
// subdomains is stopped (unless the page itself is that site).
const char *const kBlockedHosts[] = {
    // Google ads
    "doubleclick.net", "googlesyndication.com", "googleadservices.com", "adservice.google.com",
    "googletagservices.com", "2mdn.net", "pagead2.googlesyndication.com", "google-analytics.com",
    "adsense.google.com", "partner.googleadservices.com", "tpc.googlesyndication.com",
    // Exchanges, SSPs, DSPs
    "adnxs.com", "adsrvr.org", "advertising.com", "criteo.com", "criteo.net", "pubmatic.com",
    "rubiconproject.com", "openx.net", "casalemedia.com", "indexww.com", "amazon-adsystem.com",
    "adform.net", "smartadserver.com", "serving-sys.com", "yieldmo.com", "teads.tv", "media.net",
    "bidswitch.net", "sharethrough.com", "contextweb.com", "lijit.com", "sovrn.com", "33across.com",
    "zedo.com", "adition.com", "improvedigital.com", "gumgum.com", "triplelift.com", "spotxchange.com",
    "spotx.tv", "springserve.com", "adtech.de", "adtechus.com", "richmediastudio.com", "adroll.com",
    "rfihub.com", "turn.com", "mathtag.com", "tremorhub.com", "tremorvideo.com", "adblade.com",
    "undertone.com", "conversantmedia.com", "dotomi.com", "emxdgt.com", "ad-score.com", "adscale.de",
    // Native ad and content-recommendation widgets
    "taboola.com", "outbrain.com", "mgid.com", "revcontent.com", "zemanta.com", "content.ad",
    "adsupply.com", "nativeads.com", "plista.com", "ligatus.com",
    // Pop-under and aggressive networks
    "popads.net", "popcash.net", "propellerads.com", "exoclick.com", "juicyads.com", "trafficjunky.net",
    "adsterra.com", "hilltopads.net", "clickadu.com", "onclickads.net", "onclkds.com", "popunder.net",
    "adcash.com", "bidvertiser.com", "revenuehits.com", "clicksor.com", "adk2.com", "a-ads.com",
    "ad-maven.com", "admaven.com", "monetag.com", "pushame.com", "pushengage.com", "richpush.co",
    "trafficstars.com", "tsyndicate.com", "realsrv.com", "ero-advertising.com", "plugrush.com",
    "mc.yandex.ru", "an.yandex.ru", "awaps.yandex.net", "yandexadexchange.net", "adfox.ru",
    // Mobile / video ad SDK hosts that web pages embed
    "adcolony.com", "applovin.com", "mopub.com", "inmobi.com", "chartboost.com", "vungle.com",
    "adsafeprotected.com", "moatads.com", "doubleverify.com", "innovid.com", "flashtalking.com",
    // Trackers and data brokers
    "scorecardresearch.com", "quantserve.com", "quantcount.com", "krxd.net", "bluekai.com", "demdex.net",
    "everesttech.net", "rlcdn.com", "tapad.com", "bounceexchange.com", "agkn.com", "exelator.com",
    "eyeota.net", "liadm.com", "crwdcntrl.net", "adsymptotic.com", "id5-sync.com", "pippio.com",
    "mookie1.com", "owneriq.net", "simpli.fi", "bidr.io", "ml314.com", "sitescout.com", "w55c.net",
    "outbrainimg.com", "taboolasyndication.com", "hotjar.io", "mxpnl.com", "fullstory.com",
    // Turkish and regional ad servers
    "reklamstore.com", "adnetwork.com.tr", "admatic.com.tr", "adhood.com", "adpone.com", "yenibiradserver.com",
};

// Pieces of a URL that give an ad request away. Matched in the lowercase URL
// of a non-page request (script, image, frame, XHR...). Kept narrow so pages
// that merely mention "ads" in a path keep working.
const char *const kBlockedParts[] = {
    "/pagead/", "/pagead2/", "/adsbygoogle", "/adserver", "/ad-server", "/adframe", "/adview?",
    "/banner_ads", "/bannerads", "/ad_banner", "/advert.js", "/adverts/", "/ads.js", "/ads/show",
    "/popunder", "/popup.js", "/sponsored_", "/prebid", "doubleclick", "googlesyndication",
    "/api/stats/ads", "/ptracking", "/get_midroll_", "/pagead/viewthroughconversion",
    "/adsystem/", "/ad/delivery", "/ads/banner", "/ads?", "/ads/ad", "adservice.",
};

QSet<QString> hostSet()
{
    QSet<QString> set;
    for (const char *host : kBlockedHosts)
        set.insert(QString::fromLatin1(host));
    return set;
}

// "a.b.example.com" is blocked when "a.b.example.com", "b.example.com" or
// "example.com" is in the set.
bool hostBlocked(const QSet<QString> &set, const QString &host)
{
    QString h = host.toLower();
    while (true) {
        if (set.contains(h))
            return true;
        const int dot = h.indexOf(QLatin1Char('.'));
        if (dot < 0 || h.indexOf(QLatin1Char('.'), dot + 1) < 0)
            return false;
        h = h.mid(dot + 1);
    }
}

// True when `host` is `site` or a subdomain of it.
bool sameSite(const QString &host, const QString &site)
{
    if (host.isEmpty() || site.isEmpty())
        return false;
    return host == site || host.endsWith(QLatin1Char('.') + site) || site.endsWith(QLatin1Char('.') + host);
}

class AdBlock final : public QWebEngineUrlRequestInterceptor
{
public:
    explicit AdBlock(QObject *parent = nullptr)
        : QWebEngineUrlRequestInterceptor(parent)
        , hosts_(hostSet())
    {
        for (const char *part : kBlockedParts)
            parts_.append(QString::fromLatin1(part));
    }

    // Runs on the engine's IO thread: reads only data that never changes.
    void interceptRequest(QWebEngineUrlRequestInfo &info) override
    {
        if (!g_adblock.load(std::memory_order_relaxed))
            return;
        // The page the person asked for is never stopped.
        if (info.resourceType() == QWebEngineUrlRequestInfo::ResourceTypeMainFrame)
            return;
        const QUrl url = info.requestUrl();
        const QString scheme = url.scheme();
        if (scheme != QLatin1String("http") && scheme != QLatin1String("https")
            && scheme != QLatin1String("ws") && scheme != QLatin1String("wss"))
            return;
        const QString host = url.host().toLower();
        const QString pageHost = info.firstPartyUrl().host().toLower();
        // A site's own requests are left alone, so a site that is itself an
        // ad network's (or YouTube's own paths below) isn't broken by its list.
        const bool firstParty = sameSite(host, pageHost);
        bool block = false;
        if (!firstParty && hostBlocked(hosts_, host)) {
            block = true;
        } else {
            const QString full = url.toString(QUrl::FullyEncoded).toLower();
            for (const QString &part : parts_) {
                if (full.contains(part)) {
                    // YouTube's ad endpoints are on its own host, so they are
                    // matched even as first party; elsewhere a site's own
                    // paths are left alone.
                    const bool youtube = host.endsWith(QLatin1String("youtube.com"));
                    if (!firstParty || youtube) {
                        block = true;
                        break;
                    }
                }
            }
        }
        if (block) {
            info.block(true);
            g_blocked.fetch_add(1, std::memory_order_relaxed);
        }
    }

private:
    QSet<QString> hosts_;
    QStringList parts_;
};

AdBlock *g_interceptor = nullptr;

} // namespace

void web_engine_init()
{
    QtWebEngineQuick::initialize();
}

void web_attach_profile()
{
    // Once: the profile (and with it the engine's browser process) is made
    // the first time the Web page opens, not at startup.
    if (g_interceptor)
        return;
    QQuickWebEngineProfile *profile = QQuickWebEngineProfile::defaultProfile();
    if (!profile)
        return;
    g_interceptor = new AdBlock(profile);
    profile->setUrlRequestInterceptor(g_interceptor);
    // Downloads from a page go to the Downloads folder.
    QObject::connect(profile, &QQuickWebEngineProfile::downloadRequested, profile,
                     [](QQuickWebEngineDownloadRequest *download) {
                         if (download)
                             download->accept();
                     });
}

bool web_engine_available()
{
    return true;
}

#else // no WebEngine in this build

void web_engine_init() {}
void web_attach_profile() {}
bool web_engine_available()
{
    return false;
}

#endif
