"""Offline tests only. No live account, media, or network."""
import runpy
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

worker = runpy.run_path(str(Path(__file__).resolve().parents[1] / "src" / "discover.py"))


def song(vid, **fields):
    return dict(videoId=vid, title="Sample", **fields)


def item(raw, kind, fallback):
    uid = raw.get("videoId") or raw.get("browseId") or raw.get("playlistId")
    return dict(kind=kind, id=uid, artist="Demo", url=fallback) if uid else None


class Discovery(unittest.TestCase):
    def setUp(self):
        self.yt = Mock()
        self.yt.get_account_info.return_value = dict(accountName="Example")

    def run_worker(self, kind, key=""):
        return worker["discover"](self.yt, dict(item=item, image_for=lambda a:"thumb"),
                                  dict(kind=kind,id=key,account="Example"))

    def test_history(self):
        a = song("one", played="Monday", feedbackToken="first")
        b = song("one", played="Tuesday", feedbackToken="second")
        self.yt.get_history.return_value = [b, a]
        got = self.run_worker("history")
        self.assertEqual(got["dates"], ["Tuesday","Monday"])
        self.assertEqual(len(got["rows"]), 2)
        self.assertNotIn("first",str(got))
        self.yt.remove_history_items.return_value = {}
        self.yt.get_history.return_value = [a, b]
        self.assertTrue(self.run_worker("forget",got["keys"][0])["removed"])
        self.yt.remove_history_items.assert_called_once_with(["second"])

    def test_stale_or_duplicate(self):
        a = song("one", played="Yesterday", feedbackToken="abc")
        self.yt.get_history.return_value = [a,a]
        key = worker["history_key"](a)
        for k in [key, "stale", ""]:
            self.assertTrue(self.run_worker("forget",k)["failed"])
        self.yt.remove_history_items.assert_not_called()

    def test_account_switched(self):
        self.yt.get_account_info.return_value = dict(accountName="Other")
        self.assertTrue(self.run_worker("forget","abc")["failed"])
        self.yt.get_history.assert_not_called()
        self.yt.remove_history_items.assert_not_called()

    def test_taste(self):
        self.yt.get_playlist.return_value = dict(tracks=[song("x"), song("y"), song("x")])
        self.yt.get_liked_songs.return_value = dict(tracks=[song("x"),song("z")])
        got = self.run_worker("taste","PLexample")
        self.assertEqual([r["id"] for r in got["rows"]],["x"])
        self.assertIn("50%",got["info"])

    def test_chart(self):
        self.yt.get_charts.return_value = dict(countries={"selected":{}}, weekly=[dict(playlistId="PL1")])
        self.assertEqual(self.run_worker("chart","UA")["rows"][0]["id"],"PL1")
        self.yt.get_charts.assert_called_once_with("UA")
        with self.assertRaises(ValueError):
            self.run_worker("chart","example")

    def test_mood(self):
        self.yt.get_mood_categories.return_value = {"Moods":[dict(params="x", title="Test")]}
        key = self.run_worker("moods")["rows"][0]["id"]
        self.yt.get_moods_genres.return_value = [dict(contents=[song("x")])]
        self.assertEqual(self.run_worker("mood",key)["rows"][0]["id"],"x")

    def test_album(self):
        self.yt.get_album.return_value = dict(title="A", year="2021", label="Test", tracks=[song("x")],
                                              other_versions=[dict(browseId="B")])
        self.assertIn("2021",self.run_worker("album","A")["info"])
        self.assertEqual(self.run_worker("editions","A")["rows"][0]["id"],"B")

    def test_discography(self):
        self.yt.get_artist.return_value = dict(albums=dict(params="pages",results=[dict(browseId="A")]))
        self.yt.get_artist_albums.return_value = [dict(browseId="A"),dict(browseId="B")]
        self.assertEqual(len(self.run_worker("discography","UC0")["rows"]),2)

    def test_recent(self):
        self.yt.get_library_songs.return_value = [song("2"),song("1")]
        self.assertEqual(self.run_worker("dated")["rows"][0]["id"],"2")
        self.yt.get_library_songs.assert_called_once_with(limit=250,order="recently_added")

    def test_genre(self):
        self.yt.get_mood_categories.return_value = {"Genres":[dict(params="x",title="Rock")]}
        self.yt.get_moods_genres.return_value = [dict(contents=[song("x",artists=[dict(id="A")])])]
        self.yt.get_library_songs.return_value = [song("2",artists=[dict(id="A")]),song("1")]
        self.assertEqual(len(self.run_worker("genre","rock")["rows"]),1)

    def test_concert_calendar(self):
        get = Mock()
        response = get.return_value
        response.status_code = 200
        def show(day, name, cancelled=False):
            return {"id":day, "life-span":{"begin":day}, "name":"Festival", "cancelled":cancelled,
                    "relations":[{"artist":{"name":name}},{"place":{"name":"Test venue"}}]}
        response.json.return_value = {"events":[show("2027-01-01","A"),show("2027-03-01","B"),
                                                show("2027-04-01","A",True),show("2027-05-01","A")]}
        result = worker["calendar"]("A",get=get,today="2027-02-01")
        self.assertEqual(result["events"],[("2027-05-01   ·   Test venue","Festival")])

    def test_local_translation(self):
        generate = Mock()
        generate.return_value.json.return_value = {"response":"Вікно\nДвері"}
        out = worker["translate"](["window","door","window",""],"Ukrainian",generate)
        self.assertEqual(out["translated"],["Вікно","Двері","Вікно",""])
        self.assertEqual(generate.call_args.args[0],"http://127.0.0.1:11434/api/generate")
        self.assertFalse(generate.call_args.kwargs["allow_redirects"])

    def test_translation_alignment(self):
        def result(text):
            response=Mock()
            response.json.return_value = {"response":text}
            return response
        generate=Mock(side_effect=[result("one joined line"),result("один"),result("два")])
        out=worker["translate"](["one","two"],"Ukrainian",generate)
        self.assertEqual(out["translated"],["один","два"])

    def test_no_session(self):
        with patch("runpy.run_path",return_value={"api":lambda:self.yt,"session_config":lambda:None}):
            self.assertEqual(worker["execute"]({"kind":"dated"}),{"signin":True})
            self.yt.get_library_songs.assert_not_called()

    def test_smart_library(self):
        self.yt.get_liked_songs.return_value={"tracks":[song("1"),song("2")]}
        self.yt.get_library_songs.return_value=[song("2"),song("3")]
        self.assertEqual(len(self.run_worker("smart")["rows"]),3)

    def test_forgotten(self):
        self.yt.get_liked_songs.return_value={"tracks":[song("1"),song("2")]}
        self.yt.get_history.return_value=[song("2")]
        self.assertEqual(self.run_worker("forgotten")["recent"],["2"])

    def test_expired_session_does_not_look_empty(self):
        self.yt.get_account_info.side_effect=KeyError("header")
        self.yt.get_liked_songs.side_effect=PermissionError()
        g={"api":lambda:self.yt,"session_config":lambda:True,
           "needs_login":lambda exc:isinstance(exc,PermissionError)}
        with patch("runpy.run_path",return_value=g):
            self.assertEqual(worker["execute"]({"kind":"history","id":""}),{"signin":True})
            self.yt.get_history.assert_not_called()

    def test_missing_header_with_valid_likes(self):
        self.yt.get_account_info.side_effect=KeyError("header")
        self.yt.get_liked_songs.return_value={"tracks":[]}
        self.yt.get_library_songs.return_value=[song("one")]
        g={"api":lambda:self.yt,"session_config":lambda:True,
           "needs_login":lambda exc:False,"item":item}
        with patch("runpy.run_path",return_value=g):
            self.assertEqual(worker["execute"]({"kind":"dated","id":""})["rows"][0]["id"],"one")

    def test_transient_failure_does_not_sign_out(self):
        self.yt.get_account_info.side_effect=TimeoutError()
        g={"api":lambda:self.yt,"session_config":lambda:True,"needs_login":lambda exc:False}
        with patch("runpy.run_path",return_value=g):
            with self.assertRaises(TimeoutError):
                worker["execute"]({"kind":"dated","id":""})
            self.yt.get_liked_songs.assert_not_called()

    def test_calendar_retry(self):
        first=Mock(status_code=503)
        second=Mock(status_code=200)
        second.json.return_value={"events":[]}
        get=Mock(side_effect=[first,second])
        with patch("time.sleep") as delay:
            result=worker["calendar"]("Test artist",get=get,today="2027-02-01")
            self.assertEqual(result["events"],[])
            delay.assert_called_once()
        self.assertEqual(get.call_count,2)
        self.assertEqual(get.call_args.args[0],"https://musicbrainz.org/ws/2/event/")

    def test_taste_shared_artists(self):
        self.yt.get_playlist.return_value=dict(tracks=[song("x", artists=[dict(id="A")])])
        self.yt.get_liked_songs.return_value=dict(tracks=[song("y", artists=[dict(id="A")])])
        result=self.run_worker("taste","PLdemo")
        self.assertEqual(result["rows"],[])
        self.assertIn("♫ 1",result["info"])
