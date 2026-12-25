"""Use synthetic cues and metadata. No live catalog or account required."""
import runpy
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock

sync = runpy.run_path(str(Path(__file__).resolve().parents[1] / "src/lyric_sync.py"))


class Cascade(unittest.TestCase):
    def setUp(self):
        self.yt=Mock()
        self.yt.get_watch_playlist.return_value={"lyrics":"id"}
        self.yt.get_lyrics.return_value={"lyrics":"Plain lines","hasTimestamps":False}
        self.req=dict(kind="lyrics",id="example0001",title="Новий світанок (feat. Юрій Руф)",
                      artist="Тінь Сонця, Юрій Руф",album="Album",duration=220)
        self.row=dict(trackName="Новий світанок",artistName="Тінь Сонця",duration=225,syncedLyrics="[00:05.00]Test")

    def test_timed_first(self):
        self.yt.get_lyrics.return_value=dict(hasTimestamps=True,lyrics=[
            SimpleNamespace(start_time=67090,end_time=69023,text="First"),
            dict(start_time=72000,end_time=76080,text="Next")])
        http=Mock()
        result=sync["resolve"](self.req,self.yt,http)
        self.assertEqual(result["credit"],"YouTube Music")
        self.assertEqual(result["text"],"[01:07.090]First\n[01:09.023]♪\n[01:12.000]Next\n[01:16.080]♪")
        self.yt.get_lyrics.assert_called_once_with("id",timestamps=True)
        http.assert_not_called()

    def test_direct_id_and_enhanced(self):
        text="[00:20.11]<00:20.11>test <00:21.84>test"
        get=Mock(return_value=dict(success=True,data=[dict(videoId='incorrectId',syncedLyrics="[00:05]Wrong"),
                           dict(videoId=self.req["id"],syncedLyrics=text)]))
        self.assertEqual(sync["resolve"](self.req,self.yt,get),dict(text=text,credit="SimpMusic"))
        get.assert_called_once_with("https://api-lyrics.simpmusic.org/v1/example0001")

    def test_plain_lrc_response(self):
        self.yt.get_watch_playlist.side_effect=TimeoutError
        self.assertEqual(sync["resolve"](self.req,self.yt,lambda u:"[00:01]Test")["credit"],"SimpMusic")

    def test_labels(self):
        for suffix in ["(ft. Other)","(Feat. Other)","(Official Video)","(Official Audio)",
                       "[Official Music Video]","(Lyric Video)","(Live)","[Remastered]",
                       "(2023 Remastered)"," - Remastered 2024","(Live in Berlin)"]:
            self.assertEqual(sync["clean"]("Test "+suffix),"Test")
        self.assertEqual(sync["clean"]("One (Two)"),"One (Two)")
        self.assertEqual(sync["first_artist"]("Жадан і Собаки"),"Жадан і Собаки")
        self.assertEqual(sync["first_artist"]("A & B"),"A")

    def test_order_and_tolerance(self):
        get=Mock(side_effect=[None,None,[],self.row])
        self.assertEqual(sync["resolve"](self.req,self.yt,get)["credit"],"LRCLIB")
        self.assertEqual([call.args[0].split("/")[-1] for call in get.call_args_list],
                         ["example0001","get","search","get"])
        exact=get.call_args_list[1].args[1]
        self.assertEqual(exact,dict(artist_name=self.req["artist"],track_name="Новий світанок",album_name="Album",duration=220))
        self.assertEqual(get.call_args_list[3].args[1]["artist_name"],"Тінь Сонця")

    def test_nearest_version(self):
        get=Mock(side_effect=[{},None,[],None,[self.row,dict(self.row,duration=221,syncedLyrics="[00:04]Near")]])
        self.assertEqual(sync["resolve"](self.req,self.yt,get)["text"],"[00:04]Near")

    def test_plain_fallback(self):
        get=Mock(side_effect=[{},None,[],None,[dict(self.row,duration=225.01),
            dict(self.row,trackName="Other"),dict(self.row,artistName="Other")]])
        self.assertEqual(sync["resolve"](self.req,self.yt,get),dict(text="Plain lines",credit="YouTube Music"))

    def test_rate_limit(self):
        get=Mock(side_effect=[InterruptedError(),InterruptedError()])
        self.assertEqual(sync["resolve"](self.req,self.yt,get)["text"],"Plain lines")
        self.assertEqual(get.call_count,2)

    def test_clip_search(self):
        self.yt.search.return_value=[dict(videoId="example0002",title="Новий світанок (live)",artists=[]),
            dict(videoId="example0001",title="Новий світанок (Official Video)",artists=[dict(name="Тінь Сонця")]),
            dict(videoId="bad id",title="Новий світанок",artists=[])]
        result=sync["search"](dict(self.req,kind="clips"),self.yt)
        self.assertEqual(result["clips"][0]["id"],"example0001")
        self.assertEqual(len(result["clips"]),2)

    def test_match_guards(self):
        hit=dict(videoId="example0001",title=self.req["title"],artists=[dict(name=self.req["artist"])],duration_seconds=220)
        self.yt.search.return_value=[dict(hit,title="Other"),dict(hit,duration_seconds=240),dict(hit,artists=[dict(name="Wrong")])]
        req=dict(self.req,kind="match",index=0)
        self.assertIsNone(sync["search"](req,self.yt)["match"])
        self.yt.search.return_value.append(hit)
        self.assertEqual(sync["search"](req,self.yt)["match"]["id"],"example0001")
