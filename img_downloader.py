import os
import re
import sys
from pathlib import Path

import requests
from bs4 import BeautifulSoup
from urllib.parse import urljoin, urlparse
import yt_dlp
from yt_dlp.utils import DownloadError

HEADERS = {"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36"}


def ensure_target_dir(target_dir):
    target_path = Path(target_dir).expanduser()
    try:
        target_path.mkdir(parents=True, exist_ok=True)
    except OSError as err:
        raise RuntimeError(
            f"Could not create target directory '{target_path}': {err}"
        ) from err

    if not target_path.is_dir():
        raise RuntimeError(f"Target path is not a directory: '{target_path}'")

    return target_path.resolve()


def validate_url(url):
    parsed = urlparse(url)
    if parsed.scheme not in {"http", "https"} or not parsed.netloc:
        raise ValueError("A valid http or https URL is required.")

    return url


def download_4chan(url, save_dir):
    print(f"\nFetching 4chan thread: {url}...")
    try:
        response = requests.get(url, headers=HEADERS, timeout=15)
        response.raise_for_status()
    except requests.RequestException as err:
        raise RuntimeError(f"Failed to retrieve thread: {err}") from err

    soup = BeautifulSoup(response.text, "html.parser")
    file_links = soup.find_all("a", class_="fileThumb")

    if not file_links:
        raise RuntimeError("No high-res images found. Check the thread link.")

    print(f"Found {len(file_links)} files. Downloading...")
    download_count = 0
    errors = []
    valid_extensions = (".jpg", ".jpeg", ".png", ".gif", ".webm")

    for link in file_links:
        img_url = link.get("href")
        if not img_url:
            continue

        img_url = urljoin(url, img_url)
        filename = os.path.basename(urlparse(img_url).path)

        if not filename.lower().endswith(valid_extensions):
            continue

        try:
            img_response = requests.get(
                img_url, headers=HEADERS, timeout=15, stream=True
            )
            img_response.raise_for_status()
            with open(save_dir / filename, "wb") as f:
                for chunk in img_response.iter_content(chunk_size=8192):
                    if chunk:
                        f.write(chunk)
            download_count += 1
        except (requests.RequestException, OSError) as err:
            errors.append(f"{filename}: {err}")
            print(f"Error downloading {filename}: {err}", file=sys.stderr)

    if download_count == 0:
        if errors:
            raise RuntimeError(f"Failed to download any files. First error: {errors[0]}")
        raise RuntimeError("No downloadable files matched the supported file types.")

    message = f"Done! Downloaded {download_count} full-res files."
    print(message)
    return message


def download_youtube(url, save_dir):
    print(f"\nExtracting YouTube stream data for: {url}...")
    ydl_opts = {
        "format": "bestvideo+bestaudio/best",
        "outtmpl": os.path.join(save_dir, "%(title)s.%(ext)s"),
        "merge_output_format": "mp4",
        "noplaylist": True,
    }
    try:
        with yt_dlp.YoutubeDL(ydl_opts) as ydl:
            ydl.download([url])
    except DownloadError as err:
        raise RuntimeError(f"YouTube download failed: {err}") from err

    message = "Done! YouTube download complete."
    print(message)
    return message


def download_twitter(url, save_dir):
    print(f"\nAnalyzing X/Twitter link: {url}...")
    url = url.replace("x.com", "twitter.com")
    video_error = None

    ydl_opts = {
        "format": "bestvideo+bestaudio/best",
        "outtmpl": os.path.join(save_dir, "%(id)s.%(ext)s"),
        "merge_output_format": "mp4",
        "quiet": True,
        "no_warnings": True,
    }
    try:
        with yt_dlp.YoutubeDL(ydl_opts) as ydl:
            info = ydl.extract_info(url, download=False)
            formats = (info.get("formats") or []) if info else []
            has_video = (info or {}).get("vcodec") not in (None, "none") or any(
                fmt.get("vcodec") not in (None, "none") for fmt in formats
            )

            if has_video:
                print("Video detected. Downloading via yt-dlp...")
                ydl.download([url])
                message = "Done! Video downloaded."
                print(message)
                return message
    except DownloadError as err:
        video_error = err

    print("No video stream found. Checking for images...")
    render_url = url.replace("twitter.com", "vxtwitter.com")
    try:
        response = requests.get(render_url, headers=HEADERS, timeout=10)
        response.raise_for_status()
        soup = BeautifulSoup(response.text, "html.parser")
        meta_images = soup.find_all("meta", property="og:image")

        if not meta_images:
            raise RuntimeError("No media assets discovered on this tweet.")

        tweet_id = url.split("/status/")[-1].split("?")[0]
        download_count = 0
        for idx, meta in enumerate(meta_images):
            img_url = meta.get("content")
            if not img_url:
                continue

            if "name=" in img_url:
                img_url = re.sub(r"name=[^&]+", "name=large", img_url)
            elif "?" in img_url and "format" in img_url:
                img_url = img_url.split("?")[0] + "?format=png&name=large"

            filename = f"tweet_{tweet_id}_{idx + 1}.png"
            img_response = requests.get(img_url, headers=HEADERS, timeout=15)
            img_response.raise_for_status()
            with open(save_dir / filename, "wb") as f:
                f.write(img_response.content)
            download_count += 1
            print(f"Downloaded: {filename}")

        if download_count == 0:
            raise RuntimeError("No downloadable images were found on this tweet.")

        message = f"Done! Downloaded {download_count} image(s)."
        print(message)
        return message

    except (requests.RequestException, OSError, RuntimeError) as err:
        if video_error:
            raise RuntimeError(
                f"Image extraction failed: {err}. yt-dlp also failed to download video: {video_error}"
            ) from err

        raise RuntimeError(f"Image extraction failed: {err}") from err


def main():
    if len(sys.argv) != 4:
        print("Usage: python img_downloader.py [type] [url] [target]", file=sys.stderr)
        print("Supported types: youtube, twitter, 4chan", file=sys.stderr)
        return 1

    media_type = sys.argv[1].lower().strip()
    raw_url = sys.argv[2].strip()
    target_dir = sys.argv[3].strip()

    try:
        url = validate_url(raw_url)

        if not os.path.isabs(target_dir):
            current_dir = os.path.dirname(os.path.abspath(__file__))
            target_dir = os.path.join(current_dir, target_dir)

        target_dir = ensure_target_dir(target_dir)

        downloaders = {
            "4chan": download_4chan,
            "youtube": download_youtube,
            "twitter": download_twitter,
        }

        downloader = downloaders.get(media_type)
        if downloader is None:
            raise ValueError(
                f"Unknown type '{media_type}'. Choose from: youtube, twitter, 4chan"
            )

        downloader(url, target_dir)
    except (ValueError, RuntimeError) as err:
        print(f"Error: {err}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("Error: Download cancelled by user.", file=sys.stderr)
        return 130

    return 0


if __name__ == "__main__":
    sys.exit(main())
