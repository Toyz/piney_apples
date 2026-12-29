-- Who lives in the city. `npc` is their row among the disc's own townspeople
-- (battle.npcs), whose looks and name they have; `word` the keyword they know;
-- `disc` which of the disc's lines for a Grunty Ranch in Lia Fail come first: it
-- has five, and Net Slum's keeper says them in the wrong town.
return {
    {
        who = "admin", npc = 29, x = 300, y = 520, word = "lia-crownless",
        America = {
            "Welcome to Lia Fail, #0. The server is stable. It has been for nine days now.",
            "If you see a hole in the ground or a sky under your feet, please do not step into it, and tell me.",
        },
        Japan = {
            "リア・ファイルへようこそ、#0さん。サーバーは安定しています。今日で九日目です。",
            "もし地面に穴があいていたり、足元に空が見えたりしたら、踏み込まずに私へ知らせてください。",
        },
    },
    {
        who = "veteran", npc = 41, x = -320, y = 540, word = "lia-roaring",
        America = {
            "Level ninety-nine since the spring, #0. So is everybody here. There is no server after this one.",
            "So we trade our best things in a circle and watch the moon. It is a good way to be finished.",
        },
        Japan = {
            "春からずっとレベル９９だよ、#0。ここじゃみんなそうだ。この先のサーバーはないからね。",
            "だから、とっておきの品をぐるぐる交換して、月をながめてる。悪くない終わり方だろ？",
        },
    },
    {
        who = "breeder", npc = 22, x = 5190, y = -5140, z = 0, word = "lia-standing-stone", disc = { 0, 1 },
        America = {
            "The small one in the north paddock is nobody's yet. Feed it, #0, and we will see what comes of it.",
        },
        Japan = {
            "北の囲いにいる小さいのは、まだだれのものでもありません。えさをあげてみてください、#0さん。何に育つかお楽しみです。",
        },
    },
    {
        who = "watcher", npc = 105, x = 180, y = 5480, z = 1400, word = "lia-ring",
        America = {
            "Through there, when it is up. The gate was made for the moon and not for us, I think.",
            "This was the Tartarga's holy ground. They said the stone would cry out under a true king. So far it has not said a word.",
        },
        Japan = {
            "昇ってくると、ちょうどあの門の中を通るの。きっと私たちじゃなくて、月のための門なのね。",
            "ここはタルタルガ族の聖地だったの。まことの王が立てば石が叫ぶ、そう言われていたわ。今のところ、ずっと黙ったまま。",
        },
    },
    {
        who = "keeper", npc = 52, x = -3900, y = -4640, z = 60, word = "lia-moonstruck",
        America = { "It burns all night. There is no ship. But if there were one, #0." },
        Japan = { "一晩中燃やしてるんだ。船なんて来ないよ。でも、もし来たらさ、#0。" },
    },
}
