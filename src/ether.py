"""Read bounded JSON metadata only. No playback requests or user credentials."""
import http.client
import ipaddress
import json
import socket
import sys
from urllib.parse import urlsplit


def read(host, path):
    conn = http.client.HTTPSConnection(host, timeout=5)
    def public(address, timeout, *args):
        for info in socket.getaddrinfo(*address, type=socket.SOCK_STREAM):
            ip = info[4][0]
            if ipaddress.ip_address(ip).is_global:
                return socket.create_connection((ip, 443), timeout)
        raise ValueError("public endpoint required")
    conn._create_connection = public
    conn.request("GET", path, headers={"Accept": "application/json"})
    response = conn.getresponse()
    if response.status != 200 or (host != "o.tavr.media" and "json" not in response.getheader("Content-Type", "").lower()):
        return {}
    return json.loads(response.read(131072))


def metadata(source):
    if source == "bayraktar":
        data = read("o.tavr.media", "/bayraktar")
        return [{"time": row["time"][:5], "title": " — ".join(filter(None, (row.get("singer"), row.get("song"))))}
                for row in data if row.get("song")]
    host, mount = source.split("|", 1)
    data = read(host, "/status-json.xsl").get("icestats", {}).get("source", [])
    for row in data if isinstance(data, list) else [data]:
        if row.get("title") and urlsplit(row.get("listenurl", "")).path == mount:
            return [{"title": row["title"]}]
    return []


if __name__ == "__main__":
    print(json.dumps(metadata(sys.argv[1])))
