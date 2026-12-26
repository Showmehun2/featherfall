// YouTube sends its ads from the same servers as its videos, so no list of addresses stops
// them. This takes the ads out of what the player is told to play, before the player reads it,
// and skips one that gets through all the same. Put into pages while ads are blocked.
(() => {
  if (!/(^|\.)(youtube|youtube-nocookie)\.com$/.test(location.hostname)) return;
  const ADS = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
  const prune = (data) => {
    if (data && typeof data === 'object') {
      for (const holder of [data, data.playerResponse]) {
        if (holder && typeof holder === 'object') for (const key of ADS) delete holder[key];
      }
    }
    return data;
  };
  // What is fetched later, when another video is picked.
  const parse = JSON.parse;
  JSON.parse = function () { return prune(parse.apply(this, arguments)); };
  const json = Response.prototype.json;
  Response.prototype.json = function () { return json.apply(this, arguments).then(prune); };
  // What is written into the page itself.
  let first;
  try {
    Object.defineProperty(window, 'ytInitialPlayerResponse', { configurable: true, get: () => first, set: (data) => { first = prune(data); } });
  } catch (e) { /* the page has it already */ }
  // An ad on screen is muted and run to its end.
  let muted = null;
  setInterval(() => {
    const player = document.querySelector('.html5-video-player');
    const video = player && player.querySelector('video');
    if (!video) return;
    if (!player.classList.contains('ad-showing')) {
      if (muted === video) { video.muted = false; muted = null; }
      return;
    }
    if (!video.muted) { video.muted = true; muted = video; }
    if (Number.isFinite(video.duration) && video.duration > 0) video.currentTime = video.duration;
    const skip = player.querySelector('.ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button');
    if (skip) skip.click();
  }, 300);
})();
