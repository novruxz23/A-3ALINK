// SPDX-License-Identifier: GPL-3.0-or-later
// The Web page's own ad blocker, page side: hides the boxes ads were meant to
// fill and, on YouTube, skips video ads. The requests themselves are stopped
// in C++ (cpp/web_bridge.cpp). Nothing here opens a page of its own.
(function () {
    if (window.__nectarlinkAds) return;
    window.__nectarlinkAds = true;

    var css = [
        '.adsbygoogle', 'ins.adsbygoogle', '[id^="google_ads_"]', '[id^="div-gpt-ad"]',
        '[id^="aswift_"]', 'iframe[src*="doubleclick.net"]', 'iframe[src*="googlesyndication.com"]',
        'iframe[src*="adnxs.com"]', '.ad-slot', '.ad-container', '.ad-banner', '.adbanner',
        '.banner-ad', '.advertisement', '.advert', '.sponsored-ad', '#ad-top', '#ad_top',
        '[data-ad-slot]', '[data-google-query-id]', '.taboola', '#taboola-below-article',
        '.OUTBRAIN', '[id^="taboola-"]', '[class*="outbrain"]'
    ];

    var host = location.hostname;
    if (/(^|\.)youtube\.com$/.test(host)) {
        css = css.concat([
            'ytd-ad-slot-renderer', 'ytd-display-ad-renderer', 'ytd-promoted-sparkles-web-renderer',
            'ytd-promoted-video-renderer', 'ytd-banner-promo-renderer', 'ytd-in-feed-ad-layout-renderer',
            'ytd-statement-banner-renderer', '#player-ads', '.ytp-ad-overlay-container',
            '.ytp-ad-module', '.video-ads', 'ytd-rich-item-renderer:has(ytd-ad-slot-renderer)'
        ]);
        setInterval(function () {
            var player = document.querySelector('.html5-video-player');
            if (!player) return;
            var skip = document.querySelector(
                '.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern');
            if (skip) skip.click();
            if (player.classList.contains('ad-showing')) {
                var video = player.querySelector('video');
                if (video && isFinite(video.duration) && video.duration > 0) {
                    video.muted = true;
                    video.currentTime = video.duration;
                }
            }
        }, 250);
    }

    var style = document.createElement('style');
    style.textContent = css.join(',') + '{display:none !important;}';
    (document.head || document.documentElement).appendChild(style);
})();
