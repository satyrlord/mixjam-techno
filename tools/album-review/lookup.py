"""Look up album metadata for an Album Review: lookup.py release | tracks | cover

python -I tools/album-review/lookup.py release "ARTIST" "TITLE" [--year YEAR]
python -I tools/album-review/lookup.py tracks MBID
python -I tools/album-review/lookup.py cover "ARTIST" "TITLE" [--page "ARTICLE"]

`release` searches MusicBrainz for the release and prints the candidates as JSON. Official
releases come first. `tracks` prints the track list of one release. It numbers the tracks from 1
across all media. It gives each duration as M:SS, the runtime, and the release date. A missing
duration or incomplete runtime reads ?:??.

`cover` searches Wikipedia for an article and prints the cover image URL and article URL for the
review's `coverUrl` and `coverSource`. The search accepts an article when its summary names the
artist and contains album, soundtrack, score, record, or suite. It prints empty strings when it
finds no matching article with an image. `--page` reads the article that you name without those
search checks. Check the image before you use it. The search or named page can give the wrong
record.

The tools read metadata only. They never download a cover: the application does that when the
user asks for it. MusicBrainz allows one request a second, so `release` and `tracks` wait between
requests. The tool sends a descriptive user agent to both services.
"""
import argparse
import http.client
import json
import re
import sys
import time
import unicodedata
import urllib.error
import urllib.parse
import urllib.request
import uuid
from typing import NamedTuple

USER_AGENT = "MixJamTechnoAlbumReview/1.0 (https://github.com/satyrlord/mixjam-techno)"
MUSICBRAINZ = "https://musicbrainz.org/ws/2"
WIKI_API = "https://en.wikipedia.org/w/api.php"
WIKI_SUMMARY = "https://en.wikipedia.org/api/rest_v1/page/summary/"
TIMEOUT = 20
_last_musicbrainz = 0.0
# A reset connection or a truncated body is not a URLError; OSError covers both URLError and timeouts.
NETWORK_ERRORS = (OSError, http.client.HTTPException, ValueError)


def get_json(url):
    request = urllib.request.Request(
        url, headers={"User-Agent": USER_AGENT, "Accept": "application/json"}
    )
    try:
        with urllib.request.urlopen(request, timeout=TIMEOUT) as response:
            return json.loads(response.read().decode("utf-8"))
    except urllib.error.HTTPError as error:
        error.close()
        raise


def musicbrainz(path, **params):
    global _last_musicbrainz
    wait = 1.1 - (time.monotonic() - _last_musicbrainz)
    if wait > 0:
        time.sleep(wait)
    _last_musicbrainz = time.monotonic()
    params["fmt"] = "json"
    return get_json(f"{MUSICBRAINZ}/{path}?{urllib.parse.urlencode(params)}")


def phrase(value):
    """A Lucene phrase: quote the value and escape quotes and backslashes in it."""
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def clock(seconds):
    return f"{seconds // 60}:{seconds % 60:02d}"


def runtime(seconds):
    if seconds < 3600:
        return clock(seconds)
    return f"{seconds // 3600}:{clock(seconds % 3600).zfill(5)}"


def releases(artist, title, year):
    query = f"release:{phrase(title)} AND artist:{phrase(artist)}"
    if year:
        query += f" AND date:{year}"
    found = musicbrainz("release", query=query, limit="8").get("releases", [])
    found.sort(key=lambda release: (release.get("status", "").lower() != "official"))
    return [
        {
            "mbid": release["id"],
            "title": release.get("title", ""),
            "artist": "".join(
                credit.get("name", "") + credit.get("joinphrase", "")
                for credit in release.get("artist-credit", [])
            ),
            "date": release.get("date", ""),
            "status": release.get("status", ""),
            "country": release.get("country", ""),
            "tracks": release.get("track-count", 0),
        }
        for release in found
    ]


def tracks(mbid):
    # A release id is a UUID; anything else must not reach the URL path.
    data = musicbrainz(f"release/{uuid.UUID(mbid)}", inc="recordings")
    listed = []
    total = 0
    for medium in data.get("media", []):
        for track in medium.get("tracks", []):
            milliseconds = track.get("length")
            seconds = round(milliseconds / 1000) if milliseconds else None
            total += seconds or 0
            listed.append(
                {
                    "num": len(listed) + 1,
                    "title": track.get("title", "Unknown"),
                    "duration": clock(seconds) if seconds is not None else "?:??",
                }
            )
    return {
        "mbid": mbid,
        "title": data.get("title", ""),
        "date": data.get("date", ""),
        "runtime": runtime(total) if listed and all(
            track["duration"] != "?:??" for track in listed
        ) else "?:??",
        "tracks": listed,
    }


def fold(value):
    """Lowercase without accents, for comparing titles."""
    decomposed = unicodedata.normalize("NFD", value)
    return "".join(c for c in decomposed if not unicodedata.combining(c)).lower()


def page_score(page, title, artist):
    page, album, artist = fold(page), fold(title), fold(artist)
    score = 0
    score += 10 if page == album else 0
    score += 6 if album in page else 0
    score += 4 if artist in page else 0
    score += 3 if "album" in page else 0
    score -= 6 if "song" in page else 0
    score -= 8 if "disambiguation" in page else 0
    return score


def wiki_search(query):
    params = urllib.parse.urlencode(
        {"action": "query", "format": "json", "list": "search", "srsearch": query,
         "srlimit": "5", "srnamespace": "0"}
    )
    data = get_json(f"{WIKI_API}?{params}")
    return [result["title"] for result in data.get("query", {}).get("search", [])]


def wiki_summary(page):
    try:
        return get_json(WIKI_SUMMARY + urllib.parse.quote(page.replace(" ", "_"), safe=""))
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise


def clean_url(url):
    """The address without the tracking parameters that the summary API adds."""
    parts = urllib.parse.urlsplit(url)
    query = [(key, value) for key, value in urllib.parse.parse_qsl(parts.query)
             if not key.startswith("utm_")]
    return urllib.parse.urlunsplit(parts._replace(query=urllib.parse.urlencode(query)))


def describes_album(summary, artist):
    """Whether a page summary is about a record by the artist."""
    text = fold(" ".join(str(summary.get(key, "")) for key in ("description", "extract")))
    names = [fold(part).strip() for part in artist.replace("&", "/").replace(" and ", "/").split("/")]
    if not re.search(r"\b(?:album|soundtrack|score|record|suite)s?\b", text):
        return False
    # A whole-word match: "air" must not match inside "fair" or "repair".
    return any(
        name and re.search(r"(?<!\w)" + re.escape(name) + r"(?!\w)", text) for name in names
    )


class PageCover(NamedTuple):
    summary: dict  # the page summary, which describes_album reads
    cover: dict    # coverUrl, coverSource and page, as the review stores them


def page_cover(page):
    """The PageCover of one Wikipedia page (its summary and its cover fields), or None when the page
    has no usable summary or no image."""
    summary = wiki_summary(page)
    if not summary or summary.get("type") == "disambiguation":
        return None
    image = (summary.get("thumbnail") or {}).get("source") or (
        summary.get("originalimage") or {}
    ).get("source")
    if not image:
        return None
    source = (
        summary.get("content_urls", {}).get("desktop", {}).get("page")
        or "https://en.wikipedia.org/wiki/" + urllib.parse.quote(page.replace(" ", "_"))
    )
    return PageCover(summary, {"coverUrl": clean_url(image), "coverSource": source,
                               "page": summary.get("title", page)})


def cover(artist, title, page=None):
    """The cover image of the album's Wikipedia article, and the article URL.

    With `page`, read that article. Otherwise search, and accept only an article whose summary
    names the artist and calls the work an album, soundtrack, score, record, or suite.
    """
    empty = {"coverUrl": "", "coverSource": "", "page": ""}
    if page:
        found = page_cover(page)
        return found.cover if found else empty
    candidates = {}

    def add(candidate, bonus=0):
        score = page_score(candidate, title, artist) + bonus
        candidates[candidate] = max(score, candidates.get(candidate, score))

    for candidate in (title, f"{title} (album)", f"{title} ({artist} album)",
                      f"{title} (soundtrack)"):
        add(candidate, 2)
    for query in (f"{artist} {title} album", f'"{artist}" "{title}" album',
                  f'"{title}" album', f"{title} {artist}"):
        for candidate in wiki_search(query):
            add(candidate)
    ordered = sorted(candidates, key=lambda name: -candidates[name])[:8]
    for candidate in ordered:
        found = page_cover(candidate)
        if found and describes_album(found.summary, artist):
            return found.cover
    return empty


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    release = commands.add_parser("release", help="search MusicBrainz for a release")
    release.add_argument("artist")
    release.add_argument("title")
    release.add_argument("--year", type=int)
    listing = commands.add_parser("tracks", help="the track list of a MusicBrainz release")
    listing.add_argument("mbid")
    art = commands.add_parser("cover", help="the Wikipedia cover URL of an album")
    art.add_argument("artist")
    art.add_argument("title")
    art.add_argument("--page", help="read this Wikipedia article instead of searching")
    arguments = parser.parse_args(argv)
    try:
        if arguments.command == "release":
            result = releases(arguments.artist, arguments.title, arguments.year)
        elif arguments.command == "tracks":
            result = tracks(arguments.mbid)
        else:
            result = cover(arguments.artist, arguments.title, arguments.page)
    except NETWORK_ERRORS as error:
        print(f"Cannot look up the metadata: {error}", file=sys.stderr)
        return 1
    json.dump(result, sys.stdout, ensure_ascii=False, indent=2)
    print()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
