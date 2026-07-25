import os
import sys
import re
import requests
from bs4 import BeautifulSoup
from urllib.parse import urljoin, urlparse
import yt_dlp

HEADERS = {"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36"}


def ensure_target_dir(target_dir):
    try:
        os.makedirs(target_dir, exist_ok=True)
    except OSError as e:
        print(f"Error: Could not create target directory '{target_dir}': {e}")
        sys.exit(1)


def download_4chan(url, save_dir):
    print(f"\nFetching 4chan thread: {url}...")
    try:
        response = requests.get(url, headers=HEADERS, timeout=15)
        response.raise_for_status()
    except Exception as e:
        print(f"Error: Failed to retrieve thread: {e}")
        return

    soup = BeautifulSoup(response.text, "html.parser")
    file_links = soup.find_all("a", class_="fileThumb")

    if not file_links:
        print("Error: No high-res images found. Check the thread link.")
        return

    print(f"Found {len(file_links)} files. Downloading...")
    download_count = 0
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
                img_url, headers=HEADERS, timeout=10, stream=True
            )
            if img_response.status_code == 200:
                with open(os.path.join(save_dir, filename), "wb") as f:
                    for chunk in img_response.iter_content(1024):
                        f.write(chunk)
                download_count += 1
            else:
                print(f"Skipped ({img_response.status_code}): {filename}")
        except Exception as e:
            print(f"Error downloading {filename}: {e}")

    print(f"Done! Downloaded {download_count} full-res files.")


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
        print("Done! YouTube download complete.")
    except Exception as e:
        print(f"Error: YouTube download failed: {e}")


def download_twitter(url, save_dir):
    print(f"\nAnalyzing X/Twitter link: {url}...")
    url = url.replace("x.com", "twitter.com")

    # Try video extraction via yt-dlp first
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
            if info and "extractor" in info:
                print("Video detected. Downloading via yt-dlp...")
                ydl.download([url])
                print("Done! Video downloaded.")
                return
    except Exception:
        pass

    # Fallback to Image Scraping via vxtwitter
    print("No video stream found. Checking for images...")
    render_url = url.replace("twitter.com", "vxtwitter.com")
    try:
        response = requests.get(render_url, headers=HEADERS, timeout=10)
        soup = BeautifulSoup(response.text, "html.parser")
        meta_images = soup.find_all("meta", property="og:image")

        if not meta_images:
            print("Error: No media assets discovered on this tweet.")
            return

        tweet_id = url.split("/status/")[-1].split("?")[0]
        for idx, meta in enumerate(meta_images):
            img_url = meta.get("content")
            if not img_url:
                continue

            if "name=" in img_url:
                img_url = re.sub(r"name=[^&]+", "name=large", img_url)
            elif "?" in img_url and "format" in img_url:
                img_url = img_url.split("?")[0] + "?format=png&name=large"

            filename = f"tweet_{tweet_id}_{idx + 1}.png"
            img_data = requests.get(img_url, headers=HEADERS).content
            with open(os.path.join(save_dir, filename), "wb") as f:
                f.write(img_data)
            print(f"Downloaded: {filename}")

    except Exception as e:
        print(f"Error: Image extraction failed: {e}")


def main():
    # Enforce exactly 3 command-line arguments (+ script name = 4)
    if len(sys.argv) != 4:
        print("Usage: python media_downloader.py [type] [url] [target]")
        print("Supported types: youtube, twitter, 4chan")
        sys.exit(1)

    media_type = sys.argv[1].lower().strip()
    url = sys.argv[2].strip()
    target_dir = sys.argv[3].strip()

    if not os.path.isabs(target_dir):
        current_dir = os.path.dirname(os.path.abspath(__file__))
        target_dir = os.path.join(current_dir, target_dir)

    ensure_target_dir(target_dir)

    # Router logic matching your type argument
    if media_type == "4chan":
        download_4chan(url, target_dir)
    elif media_type == "youtube":
        download_youtube(url, target_dir)
    elif media_type == "twitter":
        download_twitter(url, target_dir)
    else:
        print(
            f"Error: Unknown type '{media_type}'. Choose from: youtube, twitter, 4chan"
        )
        sys.exit(1)


if __name__ == "__main__":
    main()
