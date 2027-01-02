# Decisions

Newest first. Each entry says what was decided and why.

## 2027-01-02: Wispling, Petalmoth, Starlet and the user in the realistic look (M9.5, part 2, group 3, STG-07, STG-12, STG-14, STG-15, STG-16)

- **The same decisions as for the groups before.** They have 23,350, 24,972, 24,942 and 24,754 triangles. Now all ten creatures and the user have a finer model, and the whole scene
  has less than the 400,000 that the owner allowed.
- **The user stays today's toy figure (the owner's choice).** It is no likeness: no photo was used. New are locks of hair, a jacket of cloth with a zip, hands with fingers, and
  shoes. The glasses have no panes, as before, so that every expression is seen.
- **Four new kinds of surfaces:** `hide` (the skin of a person, because `skin` is painted steel), `hair`, `cloth` and `wing`. They use the picture of velvet that is there already, in
  other sizes. So there is no new picture and no new dependency.
- **Wings are dry.** The fins of Dewdrop have drops of water on them, which does not fit a moth.
- **Petalmoth's collar is made of single locks.** As one melted shape, it looked like wax.
- **Starlet's star still shines,** now in an edge of gold. The tiny stars in its velvet shine too, with six triangles each. The whiskers
  of all three, the noses of Wispling and Petalmoth, and the antennae like feathers come from the owner's pictures.
- **A test makes sure that only Clankcub is made of painted steel,** because a part without a kind gets that one.
- The seven older models did not change: made again, they are the same byte for byte.

**Measured** with both versions in turns, in a hidden browser, with all ten and the user:

| | Group 2 | Group 3 |
|---|---|---|
| Realistic, High, whole table | 11.8 to 12.2 ms | 12.1 to 12.4 ms |
| Realistic, High, Starlet from near | 9.7 to 9.9 ms | 10.5 to 10.7 ms |
| Realistic, Medium, whole table | 10.0 to 10.3 ms | 10.7 to 10.9 ms |
| Realistic, Low, whole table | 6.3 to 6.6 ms | 6.6 to 7.0 ms |
| Drawn, High, whole table | 8.8 to 8.9 ms | 8.6 to 8.9 ms |
| Opening the realistic room, the very first time in a new browser | 5.0 to 5.1 s | 5.7 s |
| Opening it first after the browser was started again | 1.4 s | 1.5 to 1.6 s |
| Opening it after that | 1.2 to 1.4 s | 1.3 to 1.5 s |
| Memory of the whole browser, realistic | 1,338 to 1,606 MB | 1,375 to 1,611 MB |

- **The very first opening was not measured before.** The graphics card prepares all surfaces then, and the browser keeps the result. The entries below say only how long the later ones take.
- After opening and closing it eight times, nothing was left over.
- Not measured: the real window, a recording, a Mac, and a weaker computer.

## 2027-01-02: Emberling, Sproutkin and Voltkit in the realistic look (M9.5, part 2, group 2, STG-07, STG-12, STG-14, STG-15, STG-16)

- **The same decisions as for group 1:** the known shapes, velvet instead of fur, round shiny eyes, and at most 25,000 triangles for each. They have 24,688, 24,658 and 24,946.
- **Emberling keeps the stove in its belly,** although the owner's picture has only a dark ring there. The stove is its known shape, and it glows when it speaks. New are rings on the
  horns, hooves of horn with a gap, and an iron ring with rivets.
- **Sproutkin has nine petals instead of seven,** a nose and whiskers, and leaves with veins. Leaves and petals use the recipe of Dewdrop's fins, because light shines through them
  and drops lie on them. So no new kind of surface was needed.
- **Voltkit's wire stands in the foot of a lamp,** with a thread of brass. The mask, the hollow ears and the whiskers come from the owner's picture.
- **Dark horn stays dark while a character floats.** Hooves and noses turned grey in the white light, as Clankcub's glass did before. Horn gets a brighter colour instead, as rock does.
  This also changes the horn of group 1 while it floats: Frostpip's beak keeps its orange better. Their models did not change.
- No new dependency and no new picture. The three files have 2.5 MB together.

**Measured** in the same way as group 1, one run after the other. The values of group 1 for Medium and for memory are those of its own entry, from earlier the same day:

| | Group 1 | Group 2 |
|---|---|---|
| Realistic, High, whole table | 11.2 to 11.5 ms | 11.7 to 11.9 ms |
| Realistic, High, Sproutkin from near | 10.0 to 10.3 ms | 10.6 to 10.9 ms |
| Realistic, Medium / Low, whole table | 9.8 to 10.1 ms / 6.3 to 6.5 ms | 10.1 ms / 6.2 to 6.7 ms |
| Drawn, High, whole table | 8.8 to 9.0 ms | 8.7 to 8.9 ms |
| From the click until the realistic room is there, six times | 1,210 to 1,386 ms | 1,203 to 1,470 ms |
| Memory of the whole browser, realistic | 1,261 to 1,452 MB | 1,337 to 1,445 MB |

- After opening and closing it eight times, nothing was left over.
- Not measured: the real window, a recording, a Mac, and a weaker computer.

## 2027-01-02: Dewdrop, Pebblepuff and Frostpip in the realistic look (M9.5, part 2, group 1, STG-07, STG-12, STG-14, STG-15, STG-16)

**What the owner decided**

- **25,000 triangles for each new character and 400,000 for the whole scene,** instead of 270,000. Clankcub keeps its 52,000. Ten Clankcubs at the table, more than can ever
  sit there, needed 13.5 ms for a picture instead of 10.6 ms.
- **The known shapes stay,** and only materials and details come from the owner's pictures. So the characters still match their small heads in the chat.
- **Short velvet instead of fur** for the characters that are furry in the pictures.
- **Today's eyes with all their expressions, but round and shiny.**
- **Three groups,** each shown to the owner before the next. Emberling is made from the small picture of the group, if there is no larger one until then.

**How it is built, and why**

- **The models are in `assets/fine`, their scripts in `assets/blender/fine`.** `fine.py` has what all of them share, also Clankcub. The bones are those of the drawn characters,
  so every movement works with both, and a test compares them.
- **The detail of a skin is in the shader and not in the shape.** Three pictures (wet skin with drops, cracked rock, velvet), calculated from noise by `skins.py`, are laid around
  a character from three sides. That gives bumps, cracks and threads without triangles. Each kind of surface has its recipe in `real/skins.ts`.
- **Water, crystal and ice show the room behind them, bent and tinted,** read from the picture of the room that is there for reflections. three.js can do this exactly with
  `transmission`, but it would draw the whole room once more for it.
- **`MeshStandardMaterial` with small additions, not `MeshPhysicalMaterial`.** The three.js page says that the physical one costs more for every dot, and more with each effect.
- **The eyes lie on round eyeballs under the skin.** So closed eyes look like lids. A second sheet says which part is wet and which is lid. The drawn look keeps its flat eyes.
- **A character whose file is broken keeps its drawn shape.** Before, one broken file would have cost the whole realistic room.
- **Repaired on the way:** one who only listens (ELM-07) got darker only on its paint, and Clankcub's steel stayed bright. And the flat picture of a mouth counted as a wall
  when the dirt was calculated, which left a dark square around Clankcub's mouth.
- **Clankcub's black glass, steel and rubber do not light up** while it floats or is hit, as before. The first version of the repair above made its black glass grey.
  Skins with dark cracks and folds get a brighter colour while they float, and white light only in a flash. Done in the shader, the same cost 1.3 ms from near, so it is done once for each
  material and not for each dot.
- No new dependency. The files in `assets/fine` have 5.1 MB, of which Clankcub's 1.7 MB were there before.

**Measured** on the owner's PC in a hidden browser, eleven figures, 1468 x 1248 dots on High. It is the time for one picture; 60 pictures a second leave 16.7 ms.

| | Before | Now |
|---|---|---|
| Realistic, High, whole table | 10.6 to 10.8 ms | 11.3 to 11.7 ms |
| Realistic, High, two new characters from near | 10.3 to 10.5 ms | 12.1 to 12.4 ms |
| Realistic, Medium / Low, whole table | 9.0 to 9.1 ms / 5.8 to 5.9 ms | 9.8 to 10.1 ms / 6.1 to 6.6 ms |
| Drawn, High, whole table | 8.6 to 9.0 ms | 8.7 to 9.1 ms |
| From the click until the realistic room is there, twelve times | 943 to 1,077 ms | 1,191 to 1,332 ms |
| Memory of the whole browser, realistic | 1,243 to 1,417 MB | 1,261 to 1,452 MB |

- Each new character costs about 0.27 ms, half for its shape and half for its skin. With all of them that gives about 13 ms. Shadows cost almost nothing.
- Not measured: the real window, a recording, a Mac, and a weaker computer.

## 2027-01-02: The whole realistic living room, and the choice (M9.5, part 1, STG-07, STG-10, STG-16)

**What the owner decided**

- **"Realistic | 3D | Flat"** in the settings and below the room.
- **In a room without the realistic look, the drawn one is shown,** with a note and a button "Use the living room".
- **A piano in the middle of the right wall,** where the drawn room has its fireplace. Everything else is as in the drawn room.
- **The other characters stay as they are until part 2.** The settings say so.
- **For now 80,000 triangles for the room and 270,000 for the whole scene.** The final numbers come in part 2.
- A new installation starts with the drawn look. That is decided again after part 2.

**How it is built, and why**

- **The choice is saved as a yes or no of its own (`realistic`), beside `look: "3d"`.** An older Hobha cannot open settings in which `look` has a word that it does not
  know, and it would not even start. It leaves out a field that it does not know. If a choice is changed there, only "realistic" is forgotten.
- **If a file of the realistic look is missing, the drawn room comes,** and not "3D does not work". If the room is slow, the note also offers the drawn one.
- **Each wall is a piece of its own,** so three.js leaves out the walls and windows that are not in the picture. What stands there is in `assets/blender/room/walls.py`.
- **The new things have two light pictures of their own.** So the light of the back wall, which the owner knows, stays as fine as it was.
- **Each window has its own land, trees, clouds and birds.** It is one evening with one sun: it is behind the left window, where the sky is brightest, and the right window
  looks away from it. The pictures are from `outside.py`, which now knows four sides.
- **The low shelf under the back window was left out,** because the owner liked that wall as it is.
- **Small black spots where two bars of a window cross are gone,** also at the back. Two boxes lay in exactly the same plane there.
- **Low and Medium draw fewer dots,** and have a simpler fire and simpler windows. Low also has no shadows, no bumps and no reflections in the room.
- **No hidden switch is left in the app.** Films of the room are made with a build configuration outside of the repository.
- **Past its edge the picture of the land goes on mirrored.** Who looks out of a window from the side sees farther than the picture is wide.
- No new dependency.

**Measured** on the owner's PC (AMD Radeon graphics in the processor) in a hidden browser, eleven figures, 2027-01-02. It is the time for one picture; 60 pictures a second leave
16.7 ms.

| Look and quality | Dots | First view | Corner with two windows |
|---|---|---|---|
| Realistic, High | 1602 x 1248 | 10.6 ms | 10.0 ms |
| Realistic, Medium | 1281 x 998 | | 8.4 ms |
| Realistic, Low | 1041 x 811 | | 5.4 ms |
| Drawn, High, before the trial and now | 1602 x 1248 | 8.8 to 9.1 ms in both | |

The room has 75,464 triangles. The files in `assets/room` have 13.8 MB, and they are read only for this look. The fine light takes 17 minutes to calculate.

**In a real window** on the same PC and day, with ten agents and High:

| | Drawn look | Realistic look |
|---|---|---|
| Alone, recording with tools, full screen, full screen recording with tools | 60 pictures a second in each | 60 in each |
| Longest time between two pictures in these parts | 17.8 ms | 17.5 ms |
| Load of the graphics, full screen | 34 %, recording 42 % | 39 %, recording 49 % |
| From the click until the room is there, three times | 276 to 284 ms | 1,042 to 1,136 ms |

- **Memory:** in a hidden browser the drawn room needed about 670 to 720 MB for the whole browser, and the realistic one 1,190 to 1,440 MB. Most of it is on the graphics
  card, which shares the memory of the computer here. After opening and closing it eight times nothing was left over. Smaller pictures can be looked at in part 2.
- Medium is only a little faster than High on this computer. No weaker computer and no Mac has shown the room yet.

## 2027-01-02: A realistic, lively room, and what is seen when a tool runs (M9.5, STG-05, STG-10, STG-16)

**What the owner decided**

- **It is built now,** before the rest of Phase 9, as a third look beside the flat view and the drawn 3D room. Hobha stays with three.js and does not move to Bevy, because
  that would mean writing the stage again.
- **A globe for the web, floating for every other tool,** in both 3D looks. Nothing is shown while a tool waits for permission. The rules are in STG-05.
- **Nothing in the room reacts to a click for now.** The snake, the man on the sofa and the ghost come later.
- **Claude makes everything** in Blender and code. No tool that makes models from pictures is used.
- After the trial the owner said that they like it very much, and that it goes on.

**How the trial is built, and why**

- **The light of the room is calculated before, in Blender,** and saved as pictures, one for the evening and one for the fire. So soft shadows cost almost nothing while Hobha
  runs, and the fire can still flicker. The price: when a piece of furniture changes, its light has to be calculated again, which took about ten minutes.
- **Fire, view and glow are made in code** (shaders), so they never repeat. The landscape is two pictures from Blender, one behind the other, that move against each other.
- **The Earth is drawn by hand.** A map of Natural Earth (public domain) was planned, but not needed: the globe is small and easy to recognise.
- **No new dependency.** The files in `assets/room` add about 9 MB.
- **The look had no setting in the trial.** It has one since part 1 (the entry above).

**How fast it is.** Measured on 2027-01-02 on the owner's Windows PC, on the graphics inside the AMD processor, in a real window with ten agents:

| | Today's look | Realistic look |
|---|---|---|
| Alone | 60 pictures a second | 60 |
| While recording, with tools and a moving camera | 60 | 60 |
| Full screen, while recording, with tools | 60 | 60 |
| Load of the graphics, full screen | 34 %, recording 48 % | 38 %, recording 49 % |
| Load in a pause | 3 to 4 % | 11 to 28 % |

- No picture took longer than 34 ms in any of these parts, apart from the pause.
- The drawn look did not become slower: 8.3 to 8.9 ms for one picture before and after, in a hidden browser.
- **Not measured:** the Mac, a stream, a second computer, and all ten creatures in their finer form. Only Clankcub has one.

## 2027-01-02: The sign-in with Google comes after version 1 (M8.4, LIV-02, LIV-03, LIV-10)

**What the owner decided:** M8.4 is postponed until after version 1. Nothing of it was built.

- **Nothing else needs it.** LIV-02 was P1, "can slip". Streaming with the stream key stays, and the 2-hour test at the end of Phase 8 works with it.
- **For other people it is a question of its own.** Each of them would need a Google project, or Google may have to review Hobha. That is easier to decide when it is
  known who uses it.
- **The price:** the user sets title, privacy and audience in YouTube Studio. Hobha cannot make a stream unlisted by itself, and YouTube makes a new one public unless the
  user changes it. The check screen warns of that, and nobody goes live without confirming it.
- **The table `broadcasts` stays** in the first migration, and nothing uses it.

**What Google's pages said on 2027-01-02.** Read them again before building.

- **The user type ["Personal"](https://support.google.com/cloud/answer/15549945)** has no 7-day limit and needs no review. Only the account that made the project can sign in, and
  the type can never be changed. The page says nothing about YouTube or Brand Accounts. In "Testing", a sign-in ends after 7 days.
- **The client secret is shown [only once](https://support.google.com/cloud/answer/15549257),** and may not be in a repository. Clients that nobody uses for six months are deleted.
- **The permission `youtube` is enough** to [create and end a broadcast](https://developers.google.com/youtube/v3/live/docs/liveBroadcasts). `youtube.force-ssl` can also
  [delete comments](https://developers.google.com/youtube/v3/docs/comments/delete). Nothing narrower is listed.
- **[10,000 units a day](https://developers.google.com/youtube/v3/determine_quota_cost),** and each live request costs 1.
- **YouTube's [developer policies](https://developers.google.com/youtube/terms/developer-policies)** ask for a privacy policy, a link to YouTube's terms and a way to disconnect. Only a part was read.

**What was suggested for the design, and not decided**

- The user types client ID and secret into Settings. The secret and the lasting token go into the keychain, and the short token stays in memory.
- The key that Google sends for a stream counts as a stream key (SEC-01), and its address goes through `StreamAddress`.
- "Auto-stop" stays off, because it would end a stream about a minute after the network drops. So a broadcast can stay open after a crash, and Hobha has to offer to end it.

## 2027-01-02: Hobha fills up the stream itself (M8.3, LIV-05)

**What the first stream to the real YouTube showed.** The owner streamed from Windows, and YouTube said "Good". But it also warned twice that only 3.7 and 4.4 Mbit/s came,
and that it wants 6.8.

- **The reason was worse than the warning: pictures were missing.** AMD's encoder fills up small pictures, but leaves out the mark that H.264 wants at the end of what it
  filled. The next step in ffmpeg, which names the colours, then threw the whole picture away. Measured with a picture that stands still: 23 of 240 pictures were left. A
  recording made together with the stream had the same gaps. A recording alone was never touched by this, because nothing is filled up there.
- **The connection was not the reason.** The owner's upload carries about 27 Mbit/s, and a Windows program that sends as Hobha does reached 20 to 95 in four short tries.

**What was decided**

- **No encoder fills up anything any more.** What one fills up all the same is taken away before the colours are named.
- **Hobha's sender fills up each small picture** with a part that every player skips (type 12, "filler data"). So it works with every encoder, also with
  Microsoft's, which cannot do it. After a large picture, less is filled, for at most one second.
- **Only the network gets it.** The file of the stream stays small, and the 10 seconds that wait need less memory.
- **While more than half a second waits for the network, nothing is filled up.** Otherwise it would push real pictures out on a slow connection.

Measured with the new settings and the real encoders `h264_amf` and `h264_mf`, in 1080p and 720p, standing still, moving a little and much: 240 of 240 pictures each time.
**Not tried yet:** whether YouTube's warning is gone. Only the next real stream shows that.

## 2027-01-01: Streaming with a stream key: how it is built (M8.3, LIV-01 to LIV-08, SEC-01)

**The way of a picture**

- **One ffmpeg encodes window and sound, and gives the result back to Hobha.** It waits there as small encoded pieces: 10 seconds are about 18 MB. Pictures that are not
  encoded would need about 2.5 GB.
- **Every piece leaves at its place plus the delay, always.** Where nothing may be seen, the same encoder's holding screen fills the places. So the stream never gets
  shorter or less late, and a second cut takes back 10 seconds too.
- **"Without the delay" is still 1 second late.** The encoder needs a moment, and so there is one way for both.
- **The file of a stream gets the same pieces at the same moment,** without encoding them again (LIV-04). "Stop recording" takes about 10 seconds then, because what the
  user has seen until the click is still on its way.
- **One difference can remain:** if the network was so slow that a part still waited at a cut, the viewers never get that part, but the file can have it already.

**The cut (LIV-07)**

- **Hobha asks the recorder from where on nothing from before the click is in the picture or in the sound,** and throws everything before that place away, also what
  comes out of the encoder later, and what waits for the network.
- **The chat hides by the real unsent time,** plus 1 second, because the page shows a message a moment after it was written down. Messages of the user count as well.
- **After the conversation, the way back from the holding screen never shows the window again.**
- **Nobody goes live while the holding screen is on.** A stream begins anew and would not know of it, so the conversation would be seen without "Come back". If the user
  asks for the holding screen while the stream is being made, it is on as soon as the stream is there.
- **"End the stream?" covers the video first,** as the question before Stop does, and waits at most 0.3 seconds for that.

**What is sent**

- **The numbers are [YouTube's own](https://support.google.com/youtube/answer/2853702?hl=en):** constant 14 Mbit/s for 1080p or 8 for 720p, a keyframe at least every 2 seconds, AAC
  with 128 kbit/s and 44.1 kHz stereo.
- **No B-frames, although YouTube recommends two.** Those pictures need later ones too. Then the holding screen could not be put between any two groups.
- **Filler for AMD's encoder.** This was wrong, and cost pictures: see the entry of 2027-01-02.

**The sender is our own code,** about 900 lines with the protocol RTMP, and not the crate `rml_rtmp`. That one had its last release in April 2023, and the stream key would go
through it. Ours can do only what a sender needs. Our pretended YouTube could have the same mistakes as our sender, so a test also sends to ffmpeg, which others wrote.

- **The key is never given to another program.** ffmpeg could send a stream itself, but then the key would stand in its command line, where every program can read it.
- **If the connection breaks,** Hobha tries again every 2 seconds for a minute, and then waits for "Try again". Nothing of this touches the file or the conversation.
- **If the network is too slow,** old parts are left out. Otherwise the stream would get later and later.
- **While something is in the video, the sign shows only Hobha's own words.** What YouTube answers is shown when the video is covered, because nobody knows what is in it.

**New dependencies**

- `rustls` and `rustls-platform-verifier` for the encrypted connection. Both were in Hobha already, through `reqwest`. The second asks the computer itself which certificates
  are good.
- `rcgen`, only for tests: it makes the certificate of the pretended YouTube.

**What nobody has tried yet:** streaming on a Mac, and the encoders of NVIDIA, Intel and Apple with a constant bitrate.

## 2027-01-01: Streaming with a stream key: the owner's answers (M8.3, LIV-01 to LIV-08)

**What the owner decided**

- **The delay counts for the recording too,** if it is made together with the stream. So both show the same (LIV-07). The price: a crash can cost about 10 seconds
  more of the video.
- **The holding screen takes back everything that was not sent yet.** Every message with a part in that time is hidden in the chat of the video too.
- **The check screen says what it cannot know.** With only a key, there is no way to ask YouTube for channel, title and privacy. So the user looks in YouTube Studio and
  says so. Hobha warns that YouTube makes a stream public for adults unless they change it. "Unlisted by default" comes with the sign-in of M8.4.
- **1080p with 14 Mbit/s, and 720p with 8 as a choice.** These are [YouTube's own numbers](https://support.google.com/youtube/answer/2853702?hl=en). A recording made
  together with a stream has the same bitrate, because there is one encoder.
- **After the conversation, the stream shows the holding screen** until the user presses "End stream". One stream belongs to one conversation.
- **If a recording runs already, it ends, and a new one begins with the stream.** Hobha says so before.
- **The user pastes the server address too,** because YouTube's help pages do not name it. Hobha takes only addresses of YouTube, and only encrypted ones.

## 2027-01-01: Before streaming: what the owner decided, and two repairs (M8.3, LIV-06, REC-01, RUN-06)

**What the owner decided about streaming,** before anything of it was built

- **A delay of about 10 seconds** for the viewers, as a choice that is on at first. So the holding screen can also take back words that were just heard.
  The price: the user answers comments a little later, and Hobha keeps more in memory.
- **A stream begins and ends with the holding screen.**
- **The stream key goes only into the keychain,** and Hobha never shows it again. Going live is always a click of the user, and then a check screen.
- **Automatic tests use a pretended YouTube** on the same computer, never the real one.

**What the owner decided about the realistic room** (STG-16, later)

- **Hobha stays with three.js** and does not use the game engine Bevy. Stage, creatures, faces, shots and camera exist in three.js already.
- **The creatures need no fur.**

**The thin black edge on the owner's Mac.** After the window came back from the strip of Stage Manager, the picture was about 30 of 1920 pixels too small on three
sides, until the end of the video.

- **The likely reason, not proven:** a window counted as back as soon as the Mac listed it with half of its real area. So filming began while the Mac still made it larger,
  and a session on a Mac keeps its first size.
- **Now the listed size has to stand still for 120 ms too, and to fit the real one** within 2 points. The window does not count as away meanwhile: the last picture
  stays, as with every change of size.
- **After 1 second, filming begins in any case.** A black edge is better than a video that stands still.
- **Hobha writes the sizes and the width of an empty edge to the terminal** at each new session on a Mac. If the edge is still there, this shows whether the reason was
  another one. Only a try on the Mac can prove the repair.

**"End it for good?" and the list of videos are not in a video any more.**

- **The question covers the video first, as everything else does.** But it waits for the cover at most 0.3 seconds, because nothing may hold up Stop. Nothing in it is private.
- **The list of videos comes when the recording is over.** Before that, it was seen in the last 5 seconds.

## 2027-01-01: The new look of the other screens, and the holding screen (M8.7, second part, UI-10, UI-11, LIV-07)

**What the owner decided,** after trying drafts of each choice in the browser

- **A list of the sections beside the two long pages,** New conversation and Settings. Everything stays on one page, so that nothing half typed gets lost.
- **Agents in New conversation can be one line.** With three agents, the page is about a third shorter.
- **Less text in Settings,** with the rest behind "More". Costs, where words go, and that a key gets deleted stay in sight.
- **The holding screen looks like the first screen of the app:** black, with the new name and the pattern below the words. The blurred living room is gone.

**How it is built**

- **Two kinds of areas:** `.part` is a section of a page, with only a thin line above it. `.card` is a box, for one of several things or a form that is open.
- **The list of sections has links and no buttons.** The menu at the side has buttons with the same words, such as "Agents" and "Tools".
- **A click on the list also moves the keyboard to that section.** The page jumps and does not glide (UI-07).
- **No agent closes while the user writes in it.** One closes with "Close", when it is added from the saved ones, when the next one is added, or after a look at another screen.
- **The fields of a closed agent are only hidden.** What its model cannot do is said on its line too. It opens again if its provider is gone,
  also when another one has taken its place, and if Hobha refuses its name or its model.
- **Start stays at the end of New conversation,** below the line that says where the words are sent (SEC-08).
- **"Delete" is only a word now,** in all screens, because it stood out more than opening a conversation. A red arrow shows that a topic can be opened.
- **In the panel "Change…", the voices have a row of their own.** "Save changes" stays in sight, and what went wrong is said beside it.
- **The holding picture needs no 3D room any more.** `ui/holding` draws it from the same pattern and sign as the app.

**A test that was too strict on a slow computer.** `rec_01_a_session_that_stays_with_the_old_size_is_replaced` was red once on GitHub's Mac, because it had one
second of real time, and the computer stood still for a part of it. In the tests of `window.rs`, at most 50 ms of a standstill count now. With the program
stopped for 0.4 seconds again and again, in three runs, nine of the ten tests always passed. `rec_01_black_pictures_are_not_used_and_end_the_session` failed in two
of them. The likely cause is that the recorder distrusts the last 300 ms before a black picture, in real time, which is right for the app.

**The tests of the recorder compare colours more closely.** The new holding screen and the cover are both nearly black, and the tests took one for the other.

## 2027-01-01: The new look: quiet, dark or light, with a menu that closes (M8.7, UI-08, UI-09)

**What the owner decided,** after looking at pictures of six drafts

- **The last draft, "5b".** Much room, thin lines, few boxes, and the pattern in dark red at the side. This changes the plan below: the pattern is now **subtle**,
  not prominent.
- **The menu at the side can be closed** with a button of three lines.
- **The pattern and the round sign may be used.** They are a traditional print from Assam in India.

**How it is built**

- **The basic style is in `ui/src/app.css`:** the colours as variables, and four kinds of buttons. `quiet` is only words until the mouse or the keyboard is there, a usual one has a
  thin frame, `main` is solid in the colour of the text, and `stop` is solid red. So Stop is the only solid red button.
- **Dark or light follows the computer,** as before. There is no new font.
- **The round sign is drawn new** as a small SVG, in the colours of the app. The pattern is cut out of the owner's picture: half of a repeat and its mirror picture, so that the
  seams fit. It is only a mask, and the style gives it the colour for the dark and the light look.
- **Both are backgrounds from files of their own,** so the strict rules for the window stay as they are (SEC-07). For a screen reader the name is one word, "Hobha", and it is there only once.
- **Whether the menu is open is saved** with the other choices (`menu_open`). In a small window it is not, because there it is open only for a moment.
- **Nothing moves slowly when the menu closes.** Each step would give the 3D room a new size.
- **A click beside the open menu in a small window still does what it was for.** So Stop and "Cut to holding screen" need one click and not two.
- **Buttons moved to what they belong to.** "Agent thoughts" and "Open folder" are above the chat. The buttons of the room are below it and no longer cover it, and so is the sound.
  In a narrow window, thoughts, folder and sound stay, whichever half it shows. No button has new words.
- **The topic and Stop of a running conversation** are in a row above the other screens, also with the menu closed.

## 2026-12-31: A new look for the app, before streaming (planned for M8.7)

**What the owner decided**

- **The app gets a new look, in a milestone of its own before M8.3.** Viewers of a stream will see this window, and M8.3 adds new buttons and a screen of
  its own. With the look first, these are built only once.
- **Drafts first.** The owner chooses from pictures of the conversation screen before any code of the app changes. Then come the conversation screen and the
  basic style, and then the other screens.
- **The colours are red, black and white,** taken from a picture of the owner.
- **The pattern of the owner is prominent,** and not only a small decoration. It is a woven one, red on white, with borders of lines and small triangles.
- **The website e2b.dev can be an inspiration** for the screens.
- **The "o" in "Hobha" becomes a round sign,** after a picture of the owner, but in the same colours as the rest.

Everything else is still open, and the owner is asked before it is built. From STG-15 follows that nothing of that website is copied: no logo, text, picture
or font.

## 2026-12-31: A summary is written while others still speak (M8.6, CTX-03, VOI-04)

**What the owner decided**

- **It begins about three messages before it is needed.** Beginning one turn before would be a smaller change. But in the trial of Phase 7 the summary
  and the reply after it took 31 seconds, and a speech there only 12 to 28, so much of the silence would stay.
- **The price is at most one summary that nobody needs,** if the conversation ends first. Its cost counts towards the limit.
- **Only with voices.** Without them a model on this computer is always busy writing, so beginning early gains almost nothing. It can be added later
  for models of other services.
- **It is kept if the user writes, picks somebody or fires.** In M6.5 a summary for the next turn was dropped after a shot, because the shot had to wait for
  it. Nothing waits for an early one.

**How it works**

- **The next reply goes first, and then the summary.** Ollama answers one request after the other on the owner's PC: a reply that was asked one second after a
  summary had its first word after 18.9 seconds, and alone after 6.3.
- **Hobha goes through the next turns in thought,** as if everybody said as much as usual, and asks the usual rule each time (`early.rs` in
  `hobha-orchestrator`). So what stays beside the summary already has room for these messages. With a lower limit instead, the
  summary would be used up when it is needed, and the next one would follow soon.
- **It is not compared with what would be asked for later,** as a prepared reply is. Each new message changes that, and nearly every
  summary would be thrown away. It covers only messages that are saved, and those never change, so it stays true.
- **It is a task of its own,** because it may take longer than one speech. There are never two. If its turn comes first, Hobha waits for the
  rest of it, and only then the page says that a summary is being written.
- **It is saved between two turns.** Agents still read every message in full for as long as they fit. So saving it changes no prompt, and the
  prepared reply is still of use.
- **If the next turn itself needs it,** for example after a very long message, its reply is prepared as soon as the summary is ready.
- **If the early try fails, nobody is told, and it is not tried early again** until one was made in the usual way, or the user goes on after a pause.
  The early try asks only once.
- **It never begins before the answer to the user.** If they write or pick somebody, the prepared reply is thrown away, and the summary waits for a later turn.
- **A pause does not cancel it,** because it is paid for already. Stop, the end of the time and the end of the conversation do. Closing saves
  one that is ready.
- **Not begun early:** if the user picks each speaker, because nobody knows who comes next, and during the words before a tool or a shot of an agent.
- **Known limits:** if a summary is already being written when the user writes, a model on this computer finishes it first, so the answer comes later.
  A model that hangs is given up after three minutes, and then the usual way begins with three minutes of its own.

**Measured on the owner's Windows PC,** without a window: ten local voices, `qwen3.5:4b` without thinking for replies and summaries, 35 turns in 12 minutes. The
marks were written down first. It is one run with one model.

| | Phase 7, 22 turns | Now, 35 turns | Mark |
|---|---|---|---|
| Summaries | 1 | 4, no message left out | at least 2 |
| Silence because of them | 31 s | none, 11.8 s, none, and 21.6 s | |
| **Longest silence** | 31 s | **21.6 s** | **8 s, so this one was missed** |
| Silence between two speakers | 0.16 to 0.22 s in 20 of 21 | 0.16 to 0.21 s in 32 of 34 | under 1 s in 9 of 10 |
| Gaps over 0.1 s inside a speech, two voices at once, failed voices | one of 0.12 s, none, none | none | |
| Replies and summaries that were paid for | 22 and 1 | 35 and 4 | as many as were used |

- **Why it is still silent sometimes:** the log of Ollama shows it. A reply took 12 to 14 seconds there and a speech 15 to 20, so only 3 to 11 seconds
  of each speech were free. A summary took 18 to 32 seconds, and the reply that was asked meanwhile waited in line behind it. Where the speech was
  long, nobody noticed the summary.
- **Beginning earlier does not help against that,** because one model has to write everything. A model for summaries that runs somewhere else would, but it
  was not tried. It reads the conversation then.
- **The fault with the answer to the user** (it could wait behind the summary) was found by reading after this run. The run has no message of the user, so it was not
  repeated.
- **Not tried:** models of other services, and the Mac.

## 2026-12-31: The holding screen (M8.2, LIV-07, LIV-06)

**What the owner agreed to,** before anything was built

- **It works for a recording now,** because streaming comes with M8.3. The button is in the red bar, on every screen.
- **The conversation goes on, and the user still sees and hears everything.** Only the video has the holding screen and silence.
- **What was said under it stays hidden in the video.** The chat keeps every message in full, so without this the sentence would be in the video again
  as soon as the user comes back. The user can open a hidden message, which covers the video, as "Show more" does.
- **The last finished message before the click is always hidden too.** The next agent starts about 0.2 seconds after the last one, and nobody clicks that
  fast. So if the bad sentence was the last one of a message, the click falls into the next message. Without voices, people read a message mostly
  after it is finished. Sometimes this hides a harmless one. A bad message further back stays visible.
- **Coming back needs a click, and waits for the end of the message that is being spoken,** so that nobody hears half of it. It also waits for the scene of a shot.
- **Of a shot, the video still says who fired at whom,** but not the reason.
- **One calm picture with "Hobha" and "Back in a moment",** never the topic. The cover for private screens stays the plain dark one, because the voices go
  on there.
- **Ctrl+Shift+H only cuts.** So a second press by accident shows nothing.
- **Which messages are hidden is saved,** so that a second recording does not show them, also after a restart. That is the new migration `0010`.
- **Nothing for a stream was built.** Holding screen and cover sit before the encoder, and the stream of M8.3 gets its picture and sound from there.
- **For the plan of M8.3:** the button is always too late for words that were heard already. Only a stream that is sent some seconds late could take them
  back. Whether a stream begins and ends with the holding screen belongs there too.

**How it works**

- **The app decides what is hidden and when the video comes back, not the page.** `holding.rs` in `hobha-server` only calculates, so every case has a
  test. The recording listens to the conversation, and asks the store before it decides, because a shot is saved together with the last words but
  announced after them.
- **A click does the important part first:** picture and sound are cut before anything is looked up or saved. Only then does it work out what is hidden.
- **Whoever is only thinking has said nothing,** so coming back does not wait for them, and their message is not hidden. If the user lets thoughts into
  the video, a thought counts as words: the turn is hidden, and coming back waits for its end.
- **A message that the user writes while an agent is speaking under the holding screen is saved after that agent's message.** If the user comes back
  meanwhile, their own message is in the video.
- **A shot of the user that waits under the holding screen is hidden with its reason,** also if the click on “Come back” comes before the shot (the owner's
  decision, 2026-12-31). The reason was typed while the video was held back. So coming back waits for the speaker, the shot and its scene. The conversation
  itself says whether a shot waits (`Conversation::shot_waits`), so one that was taken back or has no effect any more holds nothing up. If the recording ends
  while the shot still waits, a later recording can show the reason. If the user pauses while it waits, the holding screen stays until
  they go on or take the shot back.
- **Every holding screen has a number, and "Come back" names it.** So a click that arrives late cannot end a holding screen that came after it.
- **The words of an agent are hidden by the event that began its turn,** so that a message, its words before a tool, its thoughts and the reason of its
  shot go together. Everything else, such as a message of the user, has its own number.
- **The page hides the words first, and then the video is opened,** with the same tickets as the cover (LIV-06). The holding picture stays until the window
  can be seen again, for at most 1 second. After that comes the cover, for example if the user is in Settings.
- **The sound fades within 15 ms, only in the recording.** It is cut from the place where the encoder reads, so also words that were on their way into the
  video are gone. The user hears no difference.
- **If Hobha crashes under the holding screen, everything until then counts as hidden.**
- **New direct dependency `png`:** it reads the holding picture, which is part of the program. It was in the project already, because Tauri uses it.
  `npm run holding` makes the picture from `ui/holding`, as `npm run heads` does for the avatars.
- **At most eight of the tests with the real ffmpeg record at the same time.** With two more of them, 5 of 9 runs failed on the owner's PC, because all
  together were too much for it and they measure tenths of a second. Since then, 17 of 17 runs passed.
  A smaller computer runs fewer, two thirds of its cores. With eight on four cores, as at GitHub, 7 of 9 runs failed, and with two, none of 9.
  `png` and `fdeflate` are built with optimisation in development too, as the other code for pictures is.

**What was measured, with the real ffmpeg and a pretended window, in WSL**

- **From the click to the first held picture 0.02 to 0.03 seconds,** and silence within 0.1. Nothing of the window or of the sound was in the video until
  the way back.
- **On the way back, the window was seen 0.11 seconds after the sound,** when the page had opened the video before. If it opens it only
  after the way back, as when nobody is speaking, the picture follows 0.46 seconds after the sound. The holding screen stays until then, without a dark moment.
- **After a stall of the computer, the holding screen can begin too early in the video, never too late.** The recorder makes up for missing pictures with
  what counts now.

**The trial in the real window on Windows,** with real voices, a pretended model and a video of 87 seconds. The hidden sentences had purple squares, so that they
could be counted in every picture, and all agents had the same voice, so that the sound of the hidden sentence could be searched for.

- **Four times cut and back:** in the middle of a sentence, in a pause, in a thought that the video may show, and with a shot. After a cut, none of the hidden
  words was in any of the 2601 pictures again, and the sound was silent until the way back. Without the holding screen, the same search found them.
- **No piece of the hidden sentence was heard after a way back.** The most alike sound reached 0.70, and the real one 0.96. The next voice began 0.2 to 0.3
  seconds after the way back when somebody spoke at once.
- **If nobody speaks, the window was back about 0.44 seconds after the click.** No dark picture was between the holding screen and the window.

**What was not tried:** the Mac, and real fingers on Ctrl+Shift+H. In the trial, the page got the key from the script.

## 2026-12-31: The automatic camera (M8.5, STG-09, UI-07)

**What the owner agreed to**

- **Off at first, and one choice for the whole app,** with a button beside "Reset view" and no second switch in Settings.
- **Whatever the user does with the camera stops it:** dragging, zooming, the keys, a double-click and "Reset view". A simple click on a figure does not.
- **It never begins again by itself,** only with its button. The next conversation follows the saved choice again.
- **A little nearer.** No close-ups: at double size often only two or three agents are left in the picture. The owner saw films of two strengths and
  chose the nearer one ("gentle").
- **It goes around the table, so that the speaker is seen from the front.** First it stayed on one side, and those in the front row were seen from behind.
  After the films the owner asked for the face of whoever speaks. Agents mostly speak in the order of their seats, so it usually goes from one neighbour
  to the next. With two or three agents, and when the user asks somebody, it has a longer way.
- **Not everyone stays in the picture.** The whole table already fills most windows, so every step nearer leaves somebody out. Of ten agents at least
  five are seen, and with fewer agents more than 40 of 100.
- **It follows whoever has the speech bubble,** so that camera, light and bubble always agree. In a pause and while the user writes, it stays where it is.
  If the next agent thinks for long, the bubble with "..." goes to it 4 seconds after the last words, and the camera goes along.
- **Before a shot is fired it shows the whole table,** and also at the end of a conversation.
- **With less movement it is off,** and the button is grey and says why. In the flat view and in private talks there is no button.

**How it works**

- **`follow.ts` decides what to show and when,** and `nearerTo` in `view.ts` where the camera is for that. Both only calculate. The stage asks for every
  picture that it draws.
- **One move takes 1.6 to 4 seconds, about a second for each 40 degrees, and then it rests for at least 2.4 seconds.** So a long way is not a whirl, and
  short answers and a replay at 8x cannot throw it around. A shot does not wait for that: its move takes at most 1 second, because the shot is fired after 1.2.
- **It turns only until it is within 23 degrees of the line on which the speaker looks at the middle of the table.** It sees the face at most 20 degrees
  from the side there, and turns less when two agents take turns.
- **It moves on an arc, the shorter way around, and never across the table.** "Reset view" does the same, and takes a little longer from the other side.
  A double-click still goes in a straight line, as before: on an arc from one close-up to another, the camera would go through a third figure.
- **For a shot and at the end it only goes back, on the side where it is.** A turn of half the table in less than a second would be a whirl. From the ends
  of the table it goes farther back than from the long sides, so that nobody is cut off.
- **When the room opens, it is with the speaker at once,** and the first speaker after that does not have to wait.
- **It looks 0.5 m higher than the first view.** Otherwise a long bubble had too little room above its speaker, and jumped onto the neighbours.
- **A hand that shakes by up to 5 pixels during a click does not count as dragging.** The stage used the same number already to tell a click from a drag.
- **The choice is saved with the others (`automatic_camera`),** so there is no migration. That the user moved the camera is not saved: it belongs to the
  conversation in the window.
- **The stage has tests of its own now** (`stage.test.ts`), with a pretended graphics card and the real mouse controls.

**What was measured on the owner's Windows PC, on 2026-12-31**

- **In the real window, with ten agents at the quality "High" and voices, it draws 60 pictures a second** (STG-07), standing still and moving, with and
  without recording. The slowest picture took 33 ms. The window had 1600 x 1000 pixels, so the stage was smaller than 1080p.
- **In the recorded video (75 seconds, 1080p, 30 pictures a second) 8 of 432 pictures were repeated while the camera moved,** about one in each move.
- **Turning the wheel stopped the camera there too,** and it stayed where it was. The owner tried it in the app and found it calm.

**What was not tried:** eleven figures (there were ten), a stage of 1080p, the Mac, a weaker computer, and the end of a conversation in a recorded video.

## 2026-12-30: The page with the Record button (M8.1, third step, REC-01 to REC-06, LIV-06, HIST-03, HIST-08)

**The owner agreed** to these seven points: tokens are hidden while recording, as the cost is, also from the user. "Change…" shows both, and
covers the video. "Agent thoughts" cover it too, unless a box is ticked, which is off for each new recording. A question about a tool covers it until
the answer. The button is in the top bar, and the red sign on every screen. A recording ends 5 seconds after its conversation. If Hobha is closed, it
becomes an MP4 at the next start. The file has the date and the topic in its name.

**How nothing else gets into the video** (`air.svelte.ts`)

- **The page does not draw anything else as long as the video can see it.** A click on Settings changes nothing on the screen until the app has
  said that the video is covered. A place in the page that somebody forgets is therefore not shown, instead of being recorded.
- **Every cover gives a new number, and only the newest one can open the video again.** So a request that comes late, or a page that was
  loaded again, cannot open it.
- **If covering fails,** the conversation stays on the screen. The sign says why, and "Stop recording" still works.

**Covered or worded differently, although the seven points do not name it.** "If Hobha is not sure, it covers" (LIV-06):

- "Show more" of a tool and "Read the summary" cover the video while they are open. So does the dialog for saving a file, because a Mac draws it as a
  part of the window.
- What a provider says about a fault can name an account, and the line about a new cost limit names money. While recording, both are said without that.
- The reason of a refused tool, the words of a voice service that failed, and any other fault are not in the video either. There it only says that something
  did not work. "Show more" and "Change…" say what, and cover the video.
- The first words of a tool ("Sam uses “Read files”") stay visible, without what was asked for.
- The lines with the sources under a message stay as they are, so the names of the user's files can be seen in the video. The owner decided this.

**Other decisions**

- **One task owns a recording** and is the only one that ends it, whoever asks for that: the user, the end of the conversation, a full disk, or closing.
- "Record from the beginning" starts the recording first. If that fails, the conversation does not start. If the conversation cannot start, its empty
  video is thrown away. This can only happen to a draft: `discard` keeps the video of anything that has begun.
- **The page never hears where a video is, except as text in Settings.** Four new commands open a video, show it in its folder, tell the folder and let
  the user choose one. They take only the number of a recording, or nothing (SEC-07).
- Deleting a conversation keeps its videos, unless a box is ticked. Such a video then belongs to no conversation, and only the folder shows it.
- `objc2` is a new direct dependency, on a Mac only. Tauri has the same version already. It asks for the number of the window and sets the private
  switch for a covered window.

**A fault of the recorder, found by a test that failed now and then:** if the recorder was behind when it was stopped, the last thing on the screen was
missing in the video. It holds a new picture back until its sound is due, and stopped just before that. Now the very last picture shows what it holds
back. The length stays as it was. Before, the test failed in some runs, also with the code of the last step. After, 16 runs in a row passed.

**The two tests that fail on GitHub's Mac** (still open since the last entry) now say when everything really happened. The sound is right there. The pictures
are 0.01 to 0.11 s late, because that computer is too slow and the recorder then repeats the old picture. **Only there, a test allows 0.2 s instead of
0.08 s, and only for late pictures.** A picture that is too early fails everywhere. This does not show how a real Mac does: the owner's trial has to.

**The trial in the real window on the owner's Windows PC** (ten voices, 3D room, a pretended model; a program looked at every picture). The second one
recorded a whole conversation, 9 minutes and 14 seconds or 16,617 pictures:

- Private things were on the screen 27 times during the recording. **All 1,334 pictures from these times are covered.** Twenty of the times were
  quick visits to Settings within 9 s. There the video stayed covered throughout, and it opened again within 0.5 s after the last one, as after every other. So that the check itself is checked, a pink strip was shown for 1.5 s without a cover: it
  was found there, and nowhere else.
- When the model failed, the video says only "Hugo could not answer."
- 96 to 100% of the pictures were new in every step with an open video and a visible window. While the window is minimised, the last picture stays
  and the voices go on. While Hobha waits for the answer to a question about a tool, nobody speaks, so the video is silent.
- The delay between page and video stayed within 21 ms (40 were allowed). Picture and sound have the same length.
- The voice and the picture fit together. In 31 turns from the beginning to the end, the voice began between 27 ms before and 47 ms after "X is
  speaking…" appeared, also after changes of size. One mouth, looked at picture by picture, opened about 50 ms after the voice began (90 are allowed).
- Two silences of 3.5 and 4.6 s are not lost sound: a model summed up the older messages there, and the next agent thought. M8.6 is about that.
- The recording ended 5 s after the conversation and was an MP4 a moment later. A second one was cut off by closing Hobha, and was an MP4 0.7 s
  after the next start.

The first trial ended after 5 minutes, because its pretended model failed only once and Hobha asks again after a prepared reply has failed. It also missed the
mark for the delay (about 60 ms). It read the time from the clock that Windows keeps correcting. With the steady clock the drift was gone.

**Not tried:** a Mac; and in the real window, ffmpeg being killed, a pause, and the failure of a voice service (these only in automatic tests).

## 2026-12-30: Why the picture stood still after a change of size (M8.1, REC-01)

**The cause: Hobha opened a new capture session for every size,** and that can take seconds when the processors are busy. Until the
new one runs, the old picture stays. Two trials in a real window on the owner's PC noted the times in the page, the app, the
capture and the recorder. The longest standstill there was 3.1 s, and opening the session took 2.7 s of it. Meanwhile the page
drew as always, and the recorder was at most 0.05 s behind.

| From the change of size to a new picture in the video | A new session each time | The same session, started again |
|---|---|---|
| While the conversation ran, 3 changes each | 0.52 to 0.78 s | 0.19 to 0.26 s |
| All 12 processors busy, 6 changes each | 0.96 to 3.15 s | 0.26 to 0.50 s |

- **On Windows the session stays now** and only starts again. It asks for the size of the window at each start, and all nine new sizes
  were right. If its pictures ever keep the old size, or after any fault, there is a new session as before.
- **On a Mac there is still a new one each time,** because `pinray` keeps the first size there. How long that takes is not measured.
- **The marks, written down before:** the new way always under 1 s and with the right size, the old way over 1 s at least once. Both reached.
- **What this does not prove:** in the very first trial nobody noted the times. Its 2.7 s look the same, but that is a conclusion. In the second
  trial an agent fired early, so the conversation was over before the busy part, and only the busy threads were the load there.
- **Not tried in the window:** minimising and coming back with a session that stays. Only a test with a pretended window does that.

**The delay of the picture changes before Hobha has the picture,** in the browser part and in Windows. After a change of size it
jumps in steps of about 16 ms, which is one picture of the screen. The middle of each step was from 49 to 123 ms. That is
sometimes outside the old mark of 60 to 120, but never more than 41 ms from the 90 ms that the sound waits. The PRD allows 100. **So 90 stays.**
The first trial took the start of the recording 3 ms wrong, which changes nothing.

**The tests on GitHub's Mac** failed twice in the same two places. One of them expected a fixed length although that computer makes longer pauses,
and a third test sent its request in pieces, which failed once. Both are corrected. **Still open:** in the other one the picture is 0.08 to 0.1 s later than its
sound there. It was not loosened, and now says when everything really happened.

## 2026-12-30: The picture and the file of a recording (M8.1, second step)

**The second test on the owner's Mac** (macOS 26.7.3, M4) and three runs on GitHub's Mac

- **Covered and on another Space: solved.** With `_setWindowOcclusionDetectionEnabled: false` the page drew 60 times a second and 95
  to 99% of the pictures were new. Without it, both were 0. The switch is private: Apple can take it away, so Hobha asks for it first.
- **Stage Manager** is on there, and turned out to be the harder case. A window that is minimised, **or left for another app,** becomes a
  small, tilted picture at the side. The app is told neither "minimised" nor a new size, and the video was 99% black. The Mac's list
  of windows knows the small size (75x109 instead of 864x677), so Hobha asks it. Then it counts as minimised (REC-06).
- **Minimised into the Dock** was only tried on GitHub's Mac, where the picture came back after less than a second.
- **The permission:** macOS answers "denied" at once, before the user has decided, and asked a second time during the first recording.
- macOS puts a small grey sign for "is being recorded" into the title bar. It is in the video.
- `pinray` stays. The idea of a new session after 1.5 s without a picture is dropped: a page that stands still sends none either.

**What may be seen** (`seen.rs`, LIV-06)

- A recording begins covered. It is seen only after the page has said that the conversation is on the screen, and 400 ms later, because
  pictures come late. Covering works at once. So a mistake shows too little, and never too much.
- When the window is put away, the picture from 300 ms before stays, because the last ones show how it shrinks.

**The file** (`recorder.rs`, `ffmpeg.rs`)

- **Everything follows one clock,** which starts when the encoder really runs. The one of a graphics card needs up to a second to
  wake up. Until then half a second is covered and silent.
- **A picture never comes before its sound.** If the computer is behind, the old picture is repeated. Before that rule, the picture was up
  to 0.3 s early on the owner's PC with seven recordings at once.
- **ffmpeg fetches the sound from an address with a secret part,** so no other program on the computer can take it.
- **The MKV is written every second.** Without that, a killed ffmpeg cost more than 5 seconds of a calm picture.
- **The MP4 is read once from beginning to end** before the MKV is deleted. Nothing is ever overwritten.
- **It stops while there is still space** to convert it, and 1 GB more, because a full disk would stop the database too.
- **Encoders are tried with real pictures,** those of graphics cards first. On the owner's PC it is `h264_amf`.

**New parts**

- `ffmpeg` 9.1, the month-end build of 2026-11-30 under the LGPL (version 3 or later), with a checksum, by `scripts/get_ffmpeg.py`. The
  project has moved to `FFmpeg-Builds/FFmpeg-Builds`. Its Linux build is only for tests, and has `libopenh264`.
- `pinray` `=0.2.9`, on Windows and the Mac only. On Linux it needs PipeWire, which not every system has. **So Hobha cannot record on
  Linux yet,** and says so.
- `fast_image_resize`: fits a picture into 1080p in time and without eating thin letters. `fs4`: how much space is left.
- `objc2-core-foundation` and `objc2-core-graphics`, which `pinray` and `tauri` use already: for the Mac's list of windows.

**Found by a review:** `+faststart` is left out of the MP4. With 4.7 GB, ffmpeg said nothing for 8 seconds, and after 30 Hobha takes it for
hung, so a long recording could never have been converted. And a Mac counts a window in points, but the app is told pixels: on
the owner's Retina screen, the window would always have counted as put away.

**First trial in a real window on the owner's PC** (91 seconds, three agents with real voices, `h264_amf`, marks written down before)

- **Reached:** no picture of the app in front of it. Minimised, the last picture stayed, and a new one came 0.8 s after it was back.
  "Settings" was covered in every picture. 95.8% new pictures in the calm part (mark 95). The sound is in it and does not clip.
- **Missed: covered by another app,** 88.5% new pictures instead of 90. Most are missing in the first two seconds, while that app started.
- **The delay of the picture: reached.** Its middle was 102 ms at the beginning and 94 at the end (marks: 60 to 120, at most 40 apart). The
  sound waits 90. Single pictures in calm parts were up to about 145 ms late. After "smaller" and after "Settings" the middle was
  about 62 ms. Why it changes there is not known.
- **A fault, for which no mark had been set: after the window was made larger, the picture stood still for about 3 seconds.** The other
  two changes of size cost about half a second and one second. The cause is not known. The trial cannot tell whether the
  page stopped drawing or the capture stopped delivering. (Found later on the same day, see the entry above.)

**The cost is not seen in a recording** (owner's decision, LIV-06). A video is easily shared. It is not built yet.

**Not tried yet:** whether voice and mouth fit together with real voices (90 ms), ten voices, a long recording, and ffmpeg killed in the real window. The code for the Mac (`mac.rs`, `window.rs`) was
only compiled so far, never run there.

## 2026-12-30: The sound of a recording (M8.1, first step)

**How it works** (`crates/hobha-media/src/tape.rs`)

- **A recording has a place of its own in the sounds,** and is not a second listener of the mixer. The mixer remembers for each
  sound how far the device is, so a second one asking would have disturbed what the user hears. A `Tape` only gets told
  which sound begins or is silenced, and when. It calculates the rest from the time.
- **It takes the sounds before the volume and "Mute",** and needs no sound device (REC-01). A test compares six cases, such as muted,
  no device, and headphones that are pulled out. All six recordings are exactly the same.
- **The recorder's clock drives it.** It asks for everything up to now, and never gets what has not happened yet. So sound and
  picture cannot drift apart, and a recorder that was held up misses nothing.
- **It hears only one conversation.** Private talks can speak while it is paused, and "Listen" in Settings too. Neither is
  recorded (REC-06, LIV-06).
- **The sound can wait for the picture.** How long is a number that the recorder gives, about 90 ms on Windows and 40 on the Mac.
- **With "Sound effects" off, the recording has none either.** That switch says what belongs to a scene, and not how loud it is.

**Tried on the owner's Windows PC,** with real voices and `qwen3.5:4b`: 48 seconds with everything muted and a shot of the user,
and 41 seconds through the real sound device. All 14 sentences are in the recordings, within 0.02 ms of
the moment at which the conversation said that they began. The shot and the Stop are in it, and there is no sound where nobody
spoke. The recorder never needed more than 2.2 ms for one reading.

**Not measured:** whether 90 ms is still right with real voices. That needs the picture, so it belongs to the capture step.

**A fault in the tests, not in Hobha:** to see whether a test notices it, Claude let a recording read the future. Then a loop
in the tests never ended and took all memory, and Linux ended Claude Code three times. The loop has an end now.

## 2026-12-30: What the owner decided about recording (for M8.1)

The owner agreed to all of this before anything was built. The PRD has it in Q5, Q7, REC-01, REC-02, REC-06, LIV-06 and section 13.

1. **ffmpeg comes with Hobha,** like Postgres: a separate program, in a build under the LGPL, with a fixed version and a
   checksum. For now a month-end build of BtbN for Windows. Before the release an own build, also for the Mac, because
   BtbN has none for it.
2. **LIV-06 is built already with M8.1,** and is stricter than the PRD was: only the conversation that is recorded is seen in the
   video. Every other screen is covered there, private talks included, while the user sees it as always. If Hobha is not sure, it covers.
   Agent thoughts stay hidden unless the user allows them. **Still open:** whether the cost in the top bar may be seen.
3. **The files go into `Videos\Hobha`,** and the user can choose another folder. Deleting a conversation keeps them, unless a box
   is ticked, which is off (HIST-08). One hour is about 3.7 GB at 8 Mbit/s, and converting needs the same again for a
   moment. Hobha warns before the disk is full.
4. **One recording belongs to one conversation** and ends a few seconds after it. It goes on during a pause, because a stream needs
   that later (LIV-04). While the window is minimised, the sound goes on and the last picture stays. Private talks are not recorded. A
   box "Record from the beginning" is in the setup.
5. **With "Mute" the recording still has all voices,** at their normal loudness, and the page says so. An agent that was muted alone
   stays text.
6. **No recording of the full display for now.** It would show other programs, and Hobha cannot cover those. This changes REC-01 and Q7.
7. **The mouse pointer is left out.** `pinray` can do that.
8. **A second test on the owner's Mac** comes before the capture step, for a covered and a minimised window.

The red sign of a recording is inside the window, so it is seen in the video. The owner knows that.

**Three more decisions of the same day**

- **The long silence before a summary** (31 seconds, see Phase 7 results) gets a small milestone of its own, before streaming: the
  summary is prepared while others still speak. It is M8.6 in the PRD.
- **The automatic camera** (STG-09) had no milestone. It comes right after M8.1, as M8.5.
- **The trial folders of Phase 7** may be deleted, after the owner has seen what is in them.

The new milestones have new numbers and stand in the list where they are built. So M8.2 to M8.4 still mean what older notes say.

## 2026-12-30: The recording test on the owner's Mac (spike S3)

`pinray` 0.2.9 records Hobha's window on a Mac, but not while the window is covered or minimised. MacBook Air M4, macOS 26.7.3,
the program of the branch `m0.4-spike-capture` without changes, each recording once. The marks were written down first.

| | Result | Mark |
|---|---|---|
| New pictures, full screen, 30 s | 99.4% | 98% |
| Picture behind sound | 18 to 51 ms, about 40 | 100 ms |
| The page while recording, full screen | 60 per second | 30 |
| The covering window in the recording | never | never |
| **New pictures while covered** | **none in 6 s, so this one was missed** | some |
| Window larger and smaller | right, with a new session each time | no mark |
| **Minimised, and 4 s after it came back** | **black until the end, without an error** | no mark |

- **Covered: the page itself stops.** Tauri's `background_throttling` was off, but Apple describes that setting as one for a web
  view that is in no window. So it is probably the wrong one. WebKit notices that a window is covered, and then counts the page as hidden.
  WebKit's report 331092 says that `_setWindowOcclusionDetectionEnabled:` prevents that. Apple does not document it. **Not tried.**
- **Black: `pinray` delivered black pictures as new ones,** at least 23 of about 235. Its source does not look at the status that
  macOS gives with each picture. What the recorder could do itself: keep the last picture while the window is minimised, and begin a
  new session when it is back. **Not tried.**
- **`pinray` stays for now,** because both may be solved around it. The capture step of M8.1 waits for a second test on the Mac.
- **The sound has to wait about 40 ms on that Mac,** and not 80 to 90 as on Windows. So it is measured on each system.
- The mouse pointer is in the recording. `pinray` can leave it out.
- **Not tested:** the first question for the permission, the window's title bar, longer recordings, and whether the result repeats.

## 2026-12-29: First run on the owner's Mac

- **An error from a provider is shown in its own words, and not as JSON** (SEC-01). OpenRouter's answers name the user's
  account, and NVIDIA's do too, which must not be seen on a stream. If Hobha finds no words in an answer, it shows all of
  it as before. Conversations that are already saved keep the old text.
- **The Stop hook did nothing on macOS.** Python 3.9, which comes with it, could not read the file, and Claude Code takes
  that for a success. Now it can.
- **The tests with a pretended Docker start their script once before they measure time.** macOS checks a new program at
  its first start. That took 0.16 to 0.4 seconds of the 0.6 that two tests allow, so they failed now and then.
- **The window, the keychain and the 3D room work on macOS.** The speed of the room is not measured there.

## 2026-12-29: Phase 7 results, ten agents with voices

The owner listened to a conversation of 10 agents and said that everything seemed fine. Claude had suggested to end it
after 20 turns, so the owner probably did not meet the long silence below. Before that it was tried on the same Windows PC
without a window: ten local voices, `qwen3.5:4b` without thinking, 22 turns in 7 minutes. The marks were written down first.

| | Result | Mark |
|---|---|---|
| Order of the speakers, two whole rounds | right | everyone once in each round |
| Silence between two speakers | 0.16 to 0.22 s in 20 of 21 changes | under 1 s in 9 of 10 |
| **Longest silence** | **31 s, once** | **8 s, so this one was missed** |
| Longest gap inside a speech | 0.12 s | 0.3 s |
| Two voices at once, failed voices | none | none |
| Memory of Hobha with its database and voices, without the window | at most 0.95 GB | 1.5 GB |
| From Stop until the conversation had ended | 0.26 s, and no new sentence | 2 s |
| Replies that were paid for in 22 turns | 22, and one summary | the same number |

- **The long silence came from a summary.** Ollama reads only 4,096 tokens here, so the talk had to be summed up before turn
  21 (20 s), and then the reply was written (11 s). A turn that needs a summary is not prepared (M7.3). A model that reads
  more needs summaries much later. Whether and when to change this is the owner's decision.
- **Not measured:** the sound itself after Stop, and the 3D room beside ten voices. The owner heard no problem, but
  did not name these two.
- **On the Mac** the owner tried sound and voices on 2026-12-30 and said that they seem fine. Nothing was measured there.
- **Not verified:** a normal Linux computer, and Google's real voices.

## 2026-12-29: Cloud voices from Google Gemini (M7.4)

**What the owner decided**

- **The model is `gemini-3.8-flash-lite-tts`,** with no choice in the app. The better one costs half as much again.
- **An agent has a Gemini voice only if the user picks one.** All 30 are offered, with Google's own words for them. Google does
  not say which are male or female, so Hobha does not guess.
- **It uses the key of the Gemini provider that is saved already.** Before a voice is used, the app says that the words of the
  agent go to Google, also if its model runs on this computer.
- **If Gemini fails, or its limit is reached, that speech goes on as text,** and the app says why. Hobha never takes another
  voice in silence.
- **The speed is only approximate,** because Gemini knows words such as "speaking rapidly" and no number.
- **"Mute" for everything still costs,** because it keeps the pace and so needs the sound. The app says so.
- **What the voices cost counts towards the limit for costs,** also for sentences that nobody heard.
- **Nothing was sent to Google while this was built.** The owner cannot pay for it. So the real service is not verified.

**How it works**

- **One request for each sentence** (`speech.rs` in `hobha-llm`), to `v1beta/interactions`, as Google's pages described it on
  2026-12-29. The key is only in a header. Each request says `store: false`, because otherwise Google keeps the text.
- **`Voice` has 40 names now,** and `Voice::LOCAL` the ten that run here. Only those are ever the usual voice of a creature. A
  saved voice is only text in the database, so no migration was needed.
- **No text of an agent can give Google an order.** Google reads the text word for word, says its page, except for words in
  angle brackets: it does `<laugh>` instead of reading it. So every angle bracket is taken
  out as the last step, also those that only become one on the way, such as `＜`. The words for the speed are Hobha's own.
- **Each sentence is measured and made as loud as the local voices** (`loudness.rs`), as ITU BS.1770 describes it. The local
  voices need one number each, but nobody could measure Google's beforehand. Silence at both ends is cut as for the others.
- **Hobha asks a second time only if Google was busy.** After a limit it asks nothing for as long as Google says, at most for ten
  minutes, or for one minute if Google says nothing. A new key counts at once.
- **A sentence may take 20 seconds.** After that it counts as failed, because somebody is waiting.
- **The reason of a failure goes to the page.** Before this, the chat only said that the voice did not work.
- **The key is read from the keychain only when somebody speaks with such a voice,** and is forgotten as soon as a provider is
  added, changed or deleted. With two saved Gemini providers, the first one that has a key is used.
- **A cost is written on a bill at the moment when the sentence comes** (`Bill` in `aloud.rs`). A prepared sentence has a bill of
  its own, which counts when the reply is used or thrown away, like the cost of the reply (M7.3).
- **Costs are calculated with the price of 2027 and as if the key were a paid one,** because Hobha cannot see which one it is.
  If Google does not count the tokens, they are calculated from the text and from the length of the sound.

**New dependency:** `base64`, because Google sends the sound as letters. It was already built as a part of `reqwest` and others.

**Measured with a pretended Google** that needs 0.4 seconds for each sentence, in a test that goes the whole way from the app's
server to the request (`google_voices.rs`): 0.2 seconds between two speakers, no gap inside a speech, never two requests at
once. How long the real one needs is not known.

**Known limits**

- A request that is cancelled halfway, such as with Stop, may cost something at Google that Hobha never hears of.
- An answer without usable sound may have cost something, too. Hobha does not count it.
- "Listen" also costs, and belongs to no conversation, so no total shows it.
- Google's limits for this model are only visible in the owner's account. A free key may reach them within one conversation,
  because every sentence is a request.
- The free tier may not be offered to users in the EEA, Switzerland and the UK. This matters before Hobha is published.

## 2026-12-29: The next turn is prepared, part 2 (M7.3)

**What the owner decided** (VOI-04)

- **It is always on when voices are on.** There is no switch for it. A prepared reply that is used costs nothing extra.
- **A thrown-away reply is made again only when its turn comes,** so at most one reply in each turn is wasted. After a
  message or a shot of the user, the silence is as long as before.
- **A complete reply survives a pause** if nothing has changed when the conversation goes on. One that is not complete when
  the pause begins is thrown away.
- **If preparing fails, nobody is told,** and the model is asked in the normal way when its turn comes.
- **It also happens with a limit for costs.** A request that is cancelled halfway often reports no cost, so the limit can
  be passed a little without Hobha knowing.
- **About half a second of silence between two speakers,** because the next voice could begin after 0.3 seconds, and that
  may sound rushed.

**How it works**

- **A prepared reply is only a request that began early** (`prepare.rs` in `hobha-orchestrator`). Nothing of it is saved,
  shown or done before its turn, also not its thoughts. If it is not complete then, the turn goes on listening to it.
- **It is used only if the request of its turn is exactly the same.** The request is made as always, and both are compared.
  So nobody has to list what could change meanwhile, such as messages, picks, shots, grants, limits or thinking.
- **To ask early, Hobha has to know what will be saved.** `Known` has the events of a conversation and what they add up to.
  A copy of it takes in the message that is still being spoken, and the usual rules then say who is next, with which tools.
- **The same comparison is made after each click and each warning about the time.** So a request that is of no use any more is
  cancelled at once.
- **What has to be found out before a turn is found out early, too:** how much a model reads, its tools, and the search in the
  files. So also the first round is prepared.
- **Not prepared:** the turn after an agent that uses a tool or fires, because nobody knows what comes of that, and a turn
  before which a summary is needed. Also none during the scene of a shot.
- **The first sentence becomes sound early,** but only after all sentences of the speaker, because the voices work on one
  text at a time. After a change of the speed, this one sentence may still have the old one.
- **Its cost is saved when it is used or thrown away,** and not before. Otherwise it could reach the limit for costs, and the
  conversation would end before the reply that was already paid for. After a crash that cost is not known.
- **Words that come before the turn are kept together,** and not in the thousands of small steps in which a model writes them.
  Otherwise the page would get all steps at the same moment, and miss some.
- **Before its turn the model is asked only once.** Waiting and trying again (RUN-10) begin only with the turn.

**Measured on the owner's Windows PC,** with the real voices and `qwen3.5:4b` without thinking, two or three agents, times from
the event stream. The mark, written down before, was less than 1 second if the reply was ready in time.

| | Before | Now |
|---|---|---|
| From the end of one sound to the beginning of the next speaker | 5.3 to 6.5 s | 0.16 to 0.22 s |
| The same after a message of the user | not measured | 6.8 s |
| From the end of the scene of a shot to the next speaker | not measured | 7.3 s |
| Replies that were paid for in 6, 7 and 7 undisturbed turns | not measured | 6, 7 and 7 |

- The sound itself has about 0.3 seconds of silence there, so what one hears is about half a second.
- **In one of seven conversations there was one gap of 0.3 seconds inside the first speech.** Probably because the
  next model already wrote then, and the voices are slower beside it (M7.0), but that was not proven. It did not come again,
  also not at 1.5 times the speed.

## 2026-12-29: Agents speak in conversations, part 1 (M7.3)

**What the owner decided**

- **Agents never talk over each other and never cut each other off,** and there is no option for it. So the mode "Talk over
  each other" (RUN-03, M9.1) is dropped. It was planned for Phase 9, and nothing of it was built. The database has an unused
  column `overlap` and events have an unused field `replying_to`. Both stay, because saved conversations have them.
  M9.1 would also have let agents with one key share its rate limit. That is still RUN-11, and needs a place in Phase 9.
- **Every reply gets read to its end.** Only what the user does ends one early, and at once: Stop, a shot at the speaker, and
  "Skip". The clock cuts off no voice: the 60 seconds of Q4 only limit a model that is still writing.
- **A sentence that has begun is kept whole,** marked "cut off", because the user could already read it. Later ones are
  dropped. This changes VOI-09, which kept only what was heard.
- **If the connection to a model breaks after something was heard,** that stays, marked "cut off".
- **If Hobha closes or crashes during a speech,** the conversation is paused and the turn is made again. This was the open
  question of M7.0.
- **"Skip"** shows the rest at once as text. It counts as said, so the others know it.
- **A private talk stays text while a conversation speaks,** so nobody hears two at once.
- **"Voices on" is off at first,** also in a private talk, and can be changed at any time, from the next turn on.
- **An agent that is muted only writes.** "Mute" for everything keeps the pace, without sound.
- **One speed for the whole app:** 0.8, 1, 1.2 or 1.5 times.
- **Settings also gets the volume and "Mute",** and the ten voices are made equally loud.
- **Two pull requests.** This one, which the owner listens to before merging. Then preparing the next turn (VOI-04), alone.

**How a reply is spoken**

- **It is cut into pieces while the model writes** (`hobha-voice`, `Pieces`). A sentence is complete only when the next word
  has begun, because "Dr." could go on. Sentences under 40 characters wait for the next one, and one over 300 is cut. All
  pieces together are exactly the reply, so nothing can be lost between the voice and the chat.
- **The conversation keeps the time, and not the sound device.** The speakers say when a sentence begins. From then on its
  length is known. If they say nothing for 3 seconds, that sentence is silenced and only shown. So no sound driver can stop
  a conversation (VOI-07), and it keeps its pace without a device and with "Mute".
- **Each sentence is calculated by a task of its own.** Every click of the user interrupts the waiting of a conversation,
  and the work must not begin again then.
- **A sentence that fails is tried once more,** because the first text after a crash of the voices always fails. If that fails
  too, the rest of the turn is text, and the next turn tries again.
- **Tools and shots of an agent wait for its words.** Whether they are allowed is looked at after the words, because the user
  can forbid a tool meanwhile.
- **`hobha-orchestrator` now needs `hobha-voice`,** for the pieces and the form of a spoken sentence. It does not know the
  model of the voices: the server gives it something that can speak, and the tests give it pretended voices.
- **Thoughts and costs are saved when the model has finished,** before its voice has. After a crash nobody would know them.
- **Data that a service wants back** (THK-04) is saved only with a whole reply. A service refuses it with a part.
- **`MessageCommitted` has a new field `spoken_ms`,** so that a replay shows a long speech as speaking, and not as
  thinking. It is 0 in older conversations. No migration was needed.

**Who is heard**

- **One place for all conversations** says who may speak. A running conversation keeps it until it pauses or ends, and a
  private talk only for one answer. Whoever does not get it writes that turn.
- **A voice cannot be tried in Settings while a conversation speaks.** A sample that plays ends when an agent begins.

- **The speed is saved with the choices for the whole app,** and the two switches with the settings of each conversation.
  Both places can take new values, so the database needed no migration.

**How loud**

- **Each voice has one fixed number,** measured over six texts (35 to 55 seconds for each voice) as ITU BS.1770 says.
  Before, Aoede was 6 dB louder than Michael. Between the texts one voice differs by 0.4 to 1.1 dB, and the speed makes no difference, so
  one number is enough. All are at -22 LUFS now. It is never made for each sentence, because then a quiet one would be as
  loud as the others.

**The page**

- **The mouth follows the loudness** in steps of 50 milliseconds. For words that are only written it pretends, as before.
- **"Skip this speech" is always there** while voices are on, and grey when nobody speaks, so that nothing beside it moves.
- **What the voice left out is shown below the message,** but not saved. After a restart of Hobha the note is gone.

## 2026-12-29: Local voices (M7.2)

**What the owner decided:** the plan of this milestone, with one voice for each creature, and that agents begin to speak
in conversations only in M7.3, together with the switch "Voices on".

| Creature | Voice | Creature | Voice |
|---|---|---|---|
| Emberling | Puck, American man | Frostpip | Kore, American woman |
| Dewdrop | Heart, American woman | Wispling | Nicole, American woman |
| Sproutkin | Emma, British woman | Petalmoth | Bella, American woman |
| Voltkit | Fenrir, American man | Clankcub | Michael, American man |
| Pebblepuff | Sarah, American woman | Starlet | Aoede, American woman |

New conversations take the creatures in this order, so the first four have the voices that differ most.

**New dependency: `loqui-g2p` 0.4.0** (MIT), which turns English words into sounds. It was tried in M7.0. It is young, so
the version is fixed. Only `crates/hobha-voice/src/engine.rs` knows it.

**New crate `hobha-onnx`.** The search model and the voices need the same three things: a checked download, ONNX Runtime,
and a process of their own. They were in `hobha-embed`, and are now in one place. New is that a helper which takes too
long is ended.

**The voice of an agent**

- **A saved agent keeps a voice only if the user chose one.** Otherwise it has the one of its creature, also after the
  creature is changed. That also gives older saved agents a voice. The database had the columns since the beginning.
- **In a conversation it is fixed at the start,** like the name and the creature. After-talks keep it (AFT-02).
- **Two agents may have the same voice,** if the user wants that.

**The model**

- **It runs in a process of its own,** like the search model. If it crashes, there is a message, and the next text starts it
  anew. After two minutes without work it closes, and its memory is free again, also if nobody waited for the last answer.
- **It never reads more than 150 signs of sound at once,** because its memory grows with the longest piece and is not given
  back. A longer sentence is cut after `;` or `:`, else at a dash, a comma, or a space. Very short sentences are read
  together with the next one, because the model reads them badly alone.
- **It makes the same sound as the trial.** On the owner's PC, the example of the makers and all ten samples are the same,
  except for rounding.

**What is changed before reading aloud**

- Measures after a number (km, m², cm, mm, kg, mg, ml, km/h, mph, kWh, °C, °F), dates such as 24.12.2026 and 2026-12-24, the
  fractions 1/2, 1/3, 2/3, 1/4 and 3/4, and "St." as saint or street. A date such as 3/4/2026 stays, because it can mean
  two days. "m" and "g" stay as well, because they can mean something else.
- "café" becomes "cafe", which sounds right. Emojis and marks such as `**` are left out.
- **Words in other scripts are reported,** together with the sound, and not left out in silence. The page has no place for
  that yet. It gets one when agents speak (M7.3).
- **No square bracket ever reaches the library,** because it reads `[word](/sounds/)` as an order (SEC-03).

**"Listen"**

- It always says the same sentence, so the local API cannot be used to read something else aloud.
- Whoever presses it several times hears only the last voice, and the ones between are not calculated.
- It goes through the mixer, so volume and mute count, but not the switch for the effects. If nothing could be heard, the
  page says why. The voice begins only when the sound device is open, so that its first word is not lost.

**Still open:** the voices are not equally loud. In the samples, Aoede is about twice as strong as Michael. That matters when
they talk with each other, so it belongs to M7.3.

## 2026-12-28: Sound (M7.1)

**What the owner decided** (VOI-13): sounds only for the scene of a shot. Replays are silent for now, because the page
plays them and the mixer is in the app. With "Less movement" the sounds still play.

**New dependency: `cpal` 0.18.2** (Apache-2.0). It gives Hobha the sound device on Windows, macOS and Linux, and nothing
more. Whatever is played is calculated by Hobha's own mixer (D9). Larger libraries bring a mixer of their own, and then
recording (Phase 8) could not take the sound from ours. Only `crates/hobha-media/src/device.rs` knows it.

- **macOS has to be 14.2 or newer,** says `cpal`. Hobha has not promised an older one anywhere.
- **On Linux it needs ALSA:** `libasound2-dev` for building, and `libasound2` on the computer of the user (Phase 9).

**How it works**

- **The mixer only calculates.** So the tests need no sound device. It works with 48,000 moments a second in stereo, and
  fits the result to whatever the device wants. Nothing gets louder than 1, and nothing begins or stops suddenly,
  because that clicks: Stop, mute and volume take 15 thousandths of a second.
- **A thread of its own opens the device,** so nobody who fires or presses Stop waits for a sound driver. The device is
  only open while something is heard, and 5 seconds longer, because an open one can keep a computer from sleeping.
- **Without a device everything goes on** (VOI-07). It is tried again while a scene lasts. If headphones are pulled out,
  the next device goes on where the scene is by then. Nothing that was missed is played later.
- **The conversation tells the sound when a scene begins,** after the shot is saved. It cannot wait for the sound, and
  the sound cannot fail it. Whatever ends the conversation silences it before anything else is saved. Pause does not.
- **Mute counts even if it cannot be saved.** The page then says that it will be forgotten.
- **The volume is squared,** because we hear loudness that way. 80 is the usual one.
- **The page saves its choices more rarely.** While one save is on its way, all newer choices wait together. Otherwise
  moving the volume would save twenty times.
- **The effects know the times of the picture** (`BEATS` in `ui/src/stage/scene.ts`), and a test compares both.
- **All eleven shots are about equally loud,** measured as in broadcasting (ITU BS.1770).
- **The target shatters,** like a thick plate on a stone floor (owner's decision, after listening to three versions). The
  first version was a row of small bells, and sounded as if somebody had won points. The jump down at the end of the
  scene is soft, because it covered the falling pieces.

## 2026-12-28: The trial of the voices (M7.0)

**What the owner decided for Phase 7.** It is in the PRD as VOI-01 to VOI-13, and in RUN-06, RUN-07 and ELM-14.

- **English only at first.** Conversations in other languages stay text.
- **Kokoro runs on the ONNX Runtime that Hobha has already,** and not through `sherpa-onnx`, if the trial works.
- **With voices on, the text appears sentence by sentence with the voice.** If a speaker is cut off, only what was heard
  stays.
- **A turn that is prepared meanwhile is thrown away if the user writes or fires.** It may not use tools or fire before
  it is its turn.
- **Sound effects have a switch of their own,** on by default, and are made in code.
- **Gemini is the first cloud provider.** OpenAI's speech models end on 2027-01-06.
- Stop and shots silence a voice at once, and Pause lets it finish. Speaking counts towards the time limit. Thoughts,
  code, links and the user's messages are not read aloud. Voices come slightly from the side of the seat. After-talks can
  have voices, but only one conversation is heard at a time.

**Result: fast enough on the owner's Windows PC,** with Hobha's own `onnxruntime.dll` 1.31 and `ort`. **But two marks were
missed as they were written:** the memory for the longest text, by both sizes, and words that are left out silently.
Both have an answer below. With pieces of at most about 154 signs, both sizes stay under the mark for memory.

**What the owner chose after listening**

- **The small model (92 MB).** It saves download and memory, and does not sound very different from the large one.
- **The model gets at most about one long sentence at a time.**
- **The ten voices of the trial become the defaults.** The owner had no objection to any of them. Each agent can get
  another one (M7.2).

The marks were written down before measuring. The processor is a Ryzen 5 4600H with 6 cores, and 6 threads were used:

| | Mark | Large (326 MB) | Small (92 MB) |
|---|---|---|---|
| Work for 10 seconds of speech | 5 s | 2.8 to 3.0 s | 3.4 s |
| Wait after a usual first sentence | 2 s | 1.1 s | 1.3 s |
| Wait for the first sound in a talk, middle and longest | | 1.1 and 2.5 s | 1.3 and 2.7 s |
| The same wait while a local model (Ollama) writes | | 1.9 and 3.8 s | 2.0 and 4.3 s |
| Most memory, sentence by sentence | 1 GB | 0.77 GB | 0.56 GB |
| Most memory, longest possible text at once | 1 GB | **1.43 GB, missed** | **1.19 GB, missed** |
| Work for 10 seconds with 3 threads | | 3.7 s | 4.1 s |
| Work for 10 seconds, 6 threads, while Ollama writes | | 5.0 s | 5.4 s |

- **Memory is what was in use at most.** For the longest text, 1.62 and 1.39 GB were reserved.
- **A talk of 73 seconds had no hole between two sentences** in any of these cases, also beside Ollama. But
  its text was there from the beginning. A model that still writes was not tried.
- **The small model is not faster,** in either order of measuring. It only saves download and memory.
- **Three threads look like enough.** They need a third more time and half of the processor. That was not tried beside
  Ollama or the 3D room.
- **The longest piece in that talk had 154 signs.** Longer sentences would have to be split, for example at a comma, which
  was not tried. The limit has to be kept, because the memory grows with the length and is not given back.
- **ONNX Runtime can be told not to keep memory** (`with_arena_allocator(false)`). That saves up to 0.26 GB at the end,
  but the work takes 1.5 times as long, so it stays on.
- **The model puts 0.3 to 0.5 seconds of silence around everything.** Hobha has to shorten it between two sentences.
- **Some voices are louder than a sound file allows** for a few moments (up to 1.26 of 1). The mixer needs a limit.

**Text into sounds: `loqui-g2p` 0.4.0**

- It needs no file and no internet, and knows American and British English. Opening it takes 0.6 seconds and 0.17 GB for
  both. Its code is under the MIT licence, and the word lists and small models in it under Apache-2.0, so the list of
  licences has to name them (M10.3). It has no GPL code, according to its `NOTICE`.
- **Words in other scripts, such as Chinese, Hindi or Russian, are left out silently.** This is what spoke against
  `sherpa-onnx` too. But here the package tells which words have no sounds, so Hobha can notice it (M7.2).
- **In 45 texts no sign was unknown to the model.** Right were simple names, money, years, "1990s", "9:30 pm", "Dr.",
  "AI", "USA", "GPT-5", curly apostrophes, and "read" in both tenses.
- **Wrong or odd:** "km", "kg" and "mph" are spelled, "St. Louis" becomes "S. T. Louis", "café" and "naïve" lose their
  accent and sound wrong, "°C" is only "C", "3/4" is "three four", dates such as 24.12.2026 are read as numbers, "a lead
  pipe" sounds like "to lead", and names such as "Siobhan" are guessed. Hobha can write some of these out before (M7.2).
- `[word](/sounds/)` in a text changes how a word is said. Agents must not be able to use that by accident.
- It is three months old and little used, so it stays behind one small part of `hobha-voice`. It becomes a dependency
  only with M7.2.

**Not verified:** macOS, and the speed beside the 3D room.

**Open for M7.3:** what happens to words that were written but not yet spoken when Hobha is killed. No committed message
may be lost (PRD, section 12), but such words are not committed yet (VOI-09).

The trial program is not in the repository.

## 2026-12-28: The user can fire at agents (M6.5)

**What the owner decided (ELM-14)**

- **The user pays no price.** They can go on writing, and fire again.
- **It has a switch of its own in the setup,** "I may fire at agents". It is off by default, works also when agents may
  not fire at each other, and cannot be changed later.
- **"Rounds without shots" and "Most shots" are only for agents.** Shots of the user are not counted.
- **The agents are told in one sentence** that the user may remove an agent. Without the switch they are not.
- **If the target has the turn, it is cut off at once.** If another agent has it, the shot waits, and can be taken back.
- **The user can also fire while they only listen.** Their figure is then at the table just for the scene.
- **A red laser from the eyes,** and not a blaster or a golden beam.

**How it works**

- **The shot is saved at one single place,** at the beginning of each step of the conversation, when nobody speaks. Until
  then it is only remembered. So Stop, the time limit and a shot of an agent need no special rules: the shot is checked
  again when it is saved, and has no effect if it is not possible any more.
- **There is at most one that waits.** A second one takes its place. The page offers the next one only after the first.
- **A shot that waits is forgotten when Hobha closes.** If only the page is loaded again, the shot still happens, but the
  page does not show that it waits.
- **In a pause the user cannot fire.** The scene belongs to a conversation that runs. A shot that already waits stays, and
  is fired when the conversation goes on.
- **A summary or search for the next turn is dropped when the user fires,** because it may be for the one who is hit.
- **The shooter is saved as `"user"`, or as the id of the agent as before.** So older conversations and exports stay
  readable, and no migration is needed.
- **The target is told that the user removed it, but not why,** as after a shot of an agent. It hears the reason in the
  after-talk (AFT-06), or that there was none.

**The laser**

- **Two straight beams go from the eyes to the target.** A test measures at every table, with every creature in every
  seat, that they touch nobody else.
- **Everything about it grows once and goes away once,** so it does not flicker (UI-07). With less movement, only the words
  are shown, as in the scene of an agent.
- **The flat view shows two red lines,** because there the scene has no other picture of who fired.

**New address:** `POST` and `DELETE /api/sessions/{id}/shot`. They need the token like all others (SEC-02).

## 2026-12-28: No container is deleted while it is starting (TOOL-06)

- **A container can only be deleted after its start has ended,** and a thread of its own waits for that.
- **Why:** on GitHub's computers one container still stayed after the last fix. Docker sometimes needs about 8 seconds for
  a start there. A test that gave up its command after 6 seconds was over before that, and the task that should have
  deleted the container ended with the test. The delete that was sent then came too early.
- **What is proven:** with real containers and a start slowed by 7 seconds, the old code failed in the same three tests as
  on GitHub, and the new code passed. Not proven is what exactly Docker did with the early delete there.
- **The first attempt (#38) was not enough.** It waited for the end of the start too, but in a task, and not in a thread.
- **In the app this was hardly possible,** because its runtime lives as long as Hobha. If Hobha closes during a start, the
  container still ends by itself after 150 seconds.

## 2026-12-28: After-talks in the library (M6.4)

**What the owner decided**

- **The search of the library also looks in private talks (HIST-02).** The message is shown under its conversation, with
  the agent's name, and opens there. Other agents still never see it (AFT-04).
- **The export of a conversation does not contain its private talks (HIST-07),** because the file may be given to
  somebody. Each private talk has its own Export button, and "Private talk with" stands in the name of its file.
- **The model of a private talk can be changed at any time (AFT-07),** and not only if the old one is gone. When an answer
  fails, the page offers it.

**Another model (AFT-07)**

- **It is an event of the after-talk** (`ModelChanged`), so it needs no migration. The conversation, the saved agent and
  the other after-talks keep their model. In a conversation this event is refused.
- **Hobha connects to the new model first.** If that is not possible, nothing is saved. Whether the service knows a model
  of that name is only seen at the next answer, because a change asks no model and so costs nothing.
- **After a failed answer the user writes again,** and the page says so. The new model then reads both messages.
- **A change during an answer counts from the next one,** so that the cost of this answer is booked to the model that gave
  it. If the user changes it several times during one answer, only the last choice is saved. The page shows the one that
  waits, and it can be taken back.
- **The new model gets the words, and not the earlier tool calls of this after-talk or hidden data.** Hidden data may only
  go back to the model that it came from (THK-04), and a service can refuse the numbers of another one's calls.
- **All that was known about the last model is forgotten:** how much it reads, and whether it can use tools. A summary that
  is being written at that moment is dropped, and begins anew if the new model needs one.

**The library (AFT-05, HIST-08)**

- **It lists only private talks in which something was said.** Opening one without writing leaves nothing in the list.
- **One query reads the private talks of a whole page,** so that a long library does not get slower with each of them.
- **A private talk opens with its conversation behind it,** where "Back to the conversation" leads.
- **While one is deleted, its conversation is locked,** so that it cannot be opened again at the same moment.

**New address:** `PUT /api/sessions/{id}/model` with `provider` and `model`. It needs the token like all others (SEC-02).

## 2026-12-28: A container that stayed (TOOL-06)

- **Hobha asks again if Docker does not delete a container,** every second, for at most the 150 seconds after which the
  container ends by itself. Before, it asked once and did not look at the answer.
- **Why:** on GitHub's computers one container sometimes stayed, and three tests failed. Why Docker refused is not proven.
  The last time, its start took about 8 seconds, so two deletes may have met. The answer is now in the output for
  developers, so the next refusal says its reason.
- **If Hobha closes meanwhile, nobody asks again.** Then the container ends by itself, as before.

## 2026-12-28: After-talks (M6.3)

**What the agent knows (AFT-02, AFT-06, ELM-04)**

- **It is calculated from the saved events of the conversation each time,** with the same rule that decided during the
  conversation what an agent may read. Nothing is copied into the after-talk, so there is no copy that could hold too much.
- **An agent that was shot knows nothing after the shot, and not the reason.** Also what could give it away is left out:
  summaries from after the shot, how many messages there were, and the reason in a new summary.
- **"Let it read what happened next" is an event of the after-talk** (`ToldTheRest`). It asks no model. It cannot be taken
  back, because the agent may already have talked about it.
- **If the conversation is too long, a model writes a new summary for the after-talk.** That model gets only what the
  agent knew. If it fails, the agent answers without the oldest messages, as in a conversation.
- **The agent does not see again** its earlier thoughts, and what its tools answered in the conversation. It sees all that
  was said, and its files.

**How it works (AFT-01, AFT-04, AFT-05)**

- **There is one after-talk with each agent of a conversation.** The button opens it again later. The backend takes care of
  this, and not the database, so that it can be changed without a migration.
- **An after-talk is a session of its own,** with the kind `aftertalk` and one agent. Migration `0009` says whose it is. It
  has no limits and no shots, and nobody is picked. Only one function makes one, and the general one refuses the kind.
- **It begins with the first message of the user, and never ends.** After Hobha was closed, the next message goes on by
  itself. If the model cannot be reached at that moment, nothing is saved, and the message stays in the box.
- **Stop cuts off the answer, and asks nothing before.** The page shows it only while there is an answer.
- **It keeps "thinking off for all" of its conversation.** The user can change it, and turn on tools, already before the
  first message.
- **It has its own folder for files.** Files that agents wrote in the conversation cannot be read from there.
- **`recall` searches the conversation and the after-talk,** and only what the agent may know at that moment.
- **Deleting a conversation deletes its after-talks and their files,** also if one is open. If one folder cannot be deleted,
  nothing is.
- **The library shows them since M6.4.** Before that they were reached only through their conversation.

**New addresses:** `POST /api/sessions/{id}/aftertalks` opens the after-talk with an agent, and
`POST /api/sessions/{id}/read-on` lets it read the rest. Both need the token like all others (SEC-02).

## 2026-12-28: The scene of a shot (M6.2)

**How it works (ELM-07)**

- **The scene is a calculation from one number,** the time since the shot. Nothing is remembered from one picture to the
  next, so a replay can jump to any moment of it and stand still there. It needs no model file and no new dependency:
  blaster, bolts, stars and clouds are simple shapes made in code.
- **The orchestrator waits 4 seconds after a shot,** before the next turn and also before the conversation ends or pauses.
  Stop and the time limit end the wait at once. The page has the same number (`SCENE`), and shows no scene for a shot
  that is older, for example after the page was loaded again.
- **The two are out only when the scene is over.** Until then the page says "firing" and "hit", although the saved state
  has already changed.
- **The last words leave the bubble when the bolt flies,** because they would hide it. They stay in the chat.
- **The whole reason is shown, up to 300 characters.** A long one gets smaller letters, so that the target
  can be seen. In the flat view it is on the table, in the place of the bubble. In a narrow window a long one covers the
  buttons of the stage or the names of others for these seconds. It is text, never HTML (SEC-06).

**How it looks**

- **The target flashes once, softly, in half a second.** Nothing else in the scene flashes, so it stays far below three
  flashes a second.
- **The bolt flies in an arc over those who sit in between.** Whoever fires at a direct neighbour at a full table steps
  back on the stool, because the blaster would otherwise touch the face of the target.
- **The shooter says "listening" in the 3D room,** as ELM-07 asks. The flat view keeps the word "silenced" and the faded
  head, because everybody who listens has the word "listening" there.
- **With less movement there is only the caption.** The two change their faces, but nobody moves and nothing flies.

**Speed (STG-07).** Measured at 1080p with ten creatures and the user on integrated graphics (AMD Radeon), in a hidden
Edge and not in the real window. One picture may take 16.7 ms for 60 pictures per second:

| Milliseconds for one picture (middle value) | Calm | In the scene |
|---|---|---|
| Simple, High | 8.0 to 8.1 | 8.1 to 8.4 |
| Living room, High | 8.9 to 9.0 | 9.0 to 9.3 |
| Horror, High | 8.8 to 9.2 | 8.7 to 10.3 |
| Living room, Low | 5.0 to 5.2 | 5.0 to 5.3 |

The first picture of a scene, when its shapes are made, took 10 to 23 ms.

**In a replay (HIST-06)**

- **A scene always plays at its own speed,** also at 8x. It could not be read otherwise, and would flash too fast.
- **Conversations from before M6.2 get the 4 seconds as well.** The replay adds them, and nothing saved is changed.

## 2026-12-28: Elimination, the rule (M6.1)

**The owner's decisions for Phase 6**

- **The scene of a shot is silent in M6.2** and gets its sound with the mixer in M7.1.
- **An eliminated agent may read the reason of the shot after "Let it read what happened next",** but not before. This
  changed AFT-06.
- **After a shot the next turn waits about 4 seconds,** so that the scene can be seen. Stop still works at once, and the
  time counts. This comes with the scene in M6.2.
- **An after-talk may be open while another conversation runs.** "Only one at a time" is about conversations (HIST-05).
- **In an after-talk the agent still knows the files of its conversation,** although its tools are off.
- **A model that cannot use tools cannot fire.** The setup says so, and Hobha does not search its text for a shot.
- **There is no "ask me before each shot".** This changed ELM-11.

**How a shot works (ELM-02 to ELM-06)**

- **`fire_at` is offered like a tool but is none.** It needs no grant and is not in the grid. The rules are in
  `hobha-domain`, and `hobha-tools` does not know it. No added tool can have its name.
- **An agent gets it only while it could hit somebody:** after the first rounds, and until the maximum is reached. Its
  prompt explains the rule from the beginning, but does not name the action, because small models would then call it
  before they have it.
- **What the model is told about it is always the same,** without a list of names or a count of shots. Otherwise the
  beginning of each request would change (CTX-06), and earlier thinking would be refused (THK-04).
- **What the agent said becomes its message, then comes the shot, and both are saved together.** So the target and the
  others hear the last words. Without words the turn ends as `fired`, which is no failure.
- **Tools that were asked for before the shot still run. Everything after the shot is dropped,** also text. For that the
  four formats now say where in the text each call began (`CallBegins`).
- **The shot is checked twice:** when the reply is complete, and again after the tools before it. The time may have run
  out meanwhile.
- **A shot without effect is answered like a refused tool,** with the reason. It counts towards the 8 calls of a turn.
  Hobha does not ask again (ELM-13). If the rule is off, the answer is the same as for any name that does not exist.
- **A small model fires without much reason.** Tried with `qwen3.5:4b`, four friendly agents, no thinking, and no other
  tool. With 1 round without shots, two talks ended in the second round. With the default of 2, one talk had its first
  shot in the third round and its second one six turns later. These are single trials. No maximum was tried, and no
  large model.
- **A reason is one line of at most 300 characters.** It stays in every prompt until the end, and in no summary.

**Around it**

- **The switch cannot be changed after the conversation was made.** It is part of the setup (ELM-01).
- **Whether enough agents can speak is asked before each turn,** and not only after a shot. So it also ends a
  conversation that was closed right after the shot. If it was paused, the user can still join the last agent.
- **An agent that is out needs no provider.** A conversation can go on although its key was deleted.
- **No migration:** the switch goes into the column `elimination`, which has been there since the beginning.

## 2026-12-27: Commands in a container (M5.6)

**The owner's decisions**

- **The system for commands is the official image `python:3.14-slim-trixie`:** bash and Python, about 45 MB. Without a
  network nobody can install anything later, so it has to be in there. It is downloaded only with a button in Settings.
- **A command cannot write into the workspace itself.** It could fill the disk, or leave programs and links there. Hobha
  looks at what it made, and saves it by the rules of `write_file`. This changed TOOL-06.
- **The user's documents are not in the container.** Agents read them with `read_document`.
- **The limits:** 60 seconds, 512 MB of memory, one processor, 128 processes.
- **Docker is not started by Hobha.** Settings and the grid say that it does not run.

**The container (TOOL-06, SEC-05)**

- **Nothing is mounted, not even the workspace for reading.** Its files go in as a copy, in one archive through the input
  of the program, and come back in the same way. So there is no door to the computer that could be left open, and it
  does not matter which folders Docker or Podman may see.
- **The archive that comes back is only read,** and never unpacked to the disk. Links, folders and names with a path in
  them are left out. Files that did not change are not saved again, and a file that was deleted there stays.
- **A new container for each call,** which is deleted at the end. Nothing is left of one command for the next but files.
- **No network, no rights, a system that cannot be changed, and an ordinary user** without a name. The two folders where
  it can write are in memory: 200 MB and 64 MB.
- **The image is named by its content** (`sha256`), not only by its name. So it is the one that was tested. A newer one
  comes with a new version of Hobha.
- **A file is saved whole or not at all.** A file that is too long, or that has zeros in it, is refused, and more than
  1,000 files in the folder are too many to look at.
- **The list of tools waits at most 2 seconds for Docker.** If Docker is slower, the look goes on in the background.
- **`docker rm` ends a command,** because ending the program `docker` does not. If Hobha crashes, the container ends by
  itself after at most 150 seconds.
- **The start of a container is never broken off.** Docker would make it all the same, after Hobha has tried to delete
  it, and it would stay. This happened on GitHub's computers. So the start goes on alone, and then it is deleted.
- **The settings for a proxy are emptied.** Docker adds them from the user's own settings, maybe with a password.
- **Of a long output, the first and the last 20,000 bytes are kept.**
- **An error code is a result and not a failure,** so that the agent sees what its command complained about.

**Around it**

- **Hobha uses the programs `docker` and `podman`,** in this order, and not their network interface. They are the same on
  every system. Podman is built in but has not been tried.
- **Whether commands can run is remembered,** because looking takes a second or more. Hobha looks again when it did not
  work the last time, and when Settings are opened.
- **The question before a command shows letters that nobody can see,** as in M5.5. They could make a command look like
  another one.
- **The tests with real containers run on GitHub on Linux only,** as with the database.

**New dependency**

- **`tar`** reads and writes the archive. Files from a place where a model does what it likes should not be read by code
  of our own.

## 2026-12-27: MCP servers and HTTP tools (M5.5)

**The owner's decisions**

- **An MCP server may be on this computer or in the home network,** if the user typed the address and confirmed it. HTTP
  tools can only reach the internet (SEC-04).
- **Added tools are allowed anew in each conversation,** as `write_file` is. Hobha cannot know what they do.
- **A remote server is signed in to with a token,** which is in the keychain. Signing in through the browser comes later.
- **HTTP tools can use GET and POST,** with one secret header.
- **Only text reaches the agents.** If a server also sent a picture, the agent is told that it is missing.

**MCP servers (TOOL-07)**

- **`rmcp` is the new dependency,** the official package for MCP in Rust. It knows the newest protocol and the older ones,
  and ends a program together with all that the program started. Only its client is used.
- **A local server is a normal program with the rights of the user.** Hobha cannot lock it in, and says so. It is not given
  Hobha's own environment, only the usual variables and those that the user entered for it.
- **Approved is what the user saw:** the name, the description and the input of a tool. A mark (SHA-256) stands for them.
  It is compared before a call, with a list that is at most a minute old. If it is another one, the tool stops until the
  user has approved it again. A server could otherwise change the words later, and agents read them as instructions.
- **Keys are replaced by `•••`** in everything that a server or a service says, in case it repeats them. Values shorter
  than 6 letters are not, because they would stand in many other words.
- **No redirects,** because a token could go along to another place.
- **What is confirmed is the exact command.** The page sends back what it showed, and the backend compares. Another
  program, argument, variable or value needs a new confirmation. A new name or a new token for the same address does not.
  The backend also looks at this directly before every start.
- **A key belongs to one address.** If the address changes, the token is deleted and has to be entered again.
- **Tools are called `github_create_issue`** and not `mcp:github:create_issue`, because the services of models allow only
  letters, digits, `_` and `-`. A name is made once and then stays, because grants point to it. No added tool can have
  the name of one of Hobha's own, also not `bash`.
- **The name of a deleted tool is never used again** (`0008_deleted_tools.sql`). A conversation remembers by name what
  the user allowed, so another tool with this name would be allowed at once. If a server is deleted and added again, its
  tools are called `github_create_issue_2`.
- **A change, a delete or closing the app ends a server at once,** also if it is just starting or a tool still works.
- **A proxy of the computer is used only for encrypted addresses.** It could read the token otherwise.
- **The page shows letters that nobody can see** as `⟨200B⟩`. They could hide words from the user that a model reads.
- **A tool that is switched off stops at once,** also if a conversation runs. New tools and new words reach a running
  conversation when it is paused and continued.
- **A call that finds nobody there marks the connection as gone** (2026-12-31). `rmcp` itself says so only a moment later, and until then the next call
  went to the dead server. The failed call is not repeated, because the tool may have done something already.
- **A server is started when it is needed, and ended after 10 minutes without a call.**

**HTTP tools (TOOL-08)**

- **An agent only fills in the parameters.** In the address they can stand in the path and after the `?`, never in the
  host, and whatever they contain is written so that it has no meaning there (`/` becomes `%2F`). `..` is refused.
- **A key needs an encrypted address.**

**The page**

- **The grid has a line for each tool and a column for each agent.** Before, it was the other way round. With added tools
  it became so wide that the dangerous ones were out of sight.
- **Each argument of a command stands in a box of its own,** so that it is clear what belongs together.
- **The risk of added tools is explained once for each server,** and not for each tool.

**What is saved**

- **A tool that is switched off stays in the database,** because conversations point to it. A deleted one goes, and the
  conversations stay.

**Thinking and the reading limit (CTX-04, THK-04)**

- **Thinking goes back to its model only if it leaves enough room for what tools give:** at most half of what is left.
  OpenAI, Claude and Gemini want it back together with the whole call, and a call can hold a file that is longer than all
  that the model may read. Without it, the agent is shown the short form of its call, and the model loses that one thought.
- **This is decided once for each step, before it is first sent,** and only from the steps before it. Claude refuses
  thinking if an earlier piece was taken away later, but not if it was never there. Google has a placeholder for a missing
  one. The plan was to leave out the whole step. This way the agent still sees what it did.

## 2026-12-27: Searching, web pages and written files (M5.4)

**The owner's decisions**

- **Written files are in Hobha's app data,** one folder per conversation, with a button to open it. They are not in
  "Documents", because OneDrive might upload them. Deleting the conversation deletes them too, and the question says how
  many there are.
- **Agents may replace files, but only in that folder.** At most 100 files of 1 MB each.
- **`read_document` also reads what agents wrote.**
- **Searches do not count towards the cost limit.** The chat shows each one.
- **No search service is chosen from the start.** Until there is one, agents are not told about `web_search`, and the grid
  says why.
- **The grid warns** when an agent may search or open pages without asking and the conversation has files. An address or a
  search can carry private words out.

**Written files (TOOL-05, SEC-05)**

- **Two things keep them inside:** a name has to be plain, and `cap-std` opens nothing outside of the folder, even if a link
  in it leads out.
- **Only text that no program runs on a double click.** So there are no scripts and no web pages.
- **A file is written next to the old one and then takes its place.** So nobody finds half a file.
- **They have no source numbers** and are called "written by an agent", because they prove nothing. If the user has a file
  with the same name, agents cannot use that name.
- **Deleting first renames the folder.** If a file is open in another program, that fails, and nothing is deleted. Folders
  that belong to no conversation are left alone, because they could belong to another database.

- **An agent is shown only the start and the end of a long file that it wrote,** or of anything else long that it asks a
  tool for (CTX-04). A file can be longer than all that a small model may read. The tool, the events and the chat have
  all of it. Room for this is kept free, at most 1,000 tokens. Only the data that some services
  want back unchanged is never shortened (M5.5 changed this: it is left out if it is too long). If a service then says
  "too long", the results go, as before.

**Web pages (SEC-04)**

- **The address is checked when the connection is made,** and again after each redirect. So a name cannot lead somewhere
  public first and to the user's router a moment later.
- **No proxy is used,** because it would look up the names itself, unchecked. Where only a proxy leads to the internet,
  `fetch_page` does not work.
- **Only the main part of a page is read,** if it says which one that is (`<main>`), and never its menus (`<nav>`). In a
  trial, the menus of Wikipedia took all the room that a small model had. The user's own HTML files are read whole.
  Such a model still sees only the start and the end of a long page.
- **Programs in pages do not run.** Pages that need them look empty, and the agent is told so.
- **A web link is called by its address** and not by the title of the page, which the website could change into anything.
  What comes after `?` is left out, because it may have a key in it, and providers are sent the name.
- **`[3]` in a page becomes `(3)`,** so that it does not look like one of the user's files.

**Searching the web (TOOL-10)**

- **The service and the key are looked up for each search.** So a change in Settings counts at once, and the key is read
  only when it is needed.
- **The key is deleted when another service is chosen.** Settings say so.
- **SearXNG may be on this computer,** unlike the pages that agents open, because the user typed in its address.

**Looking back (`recall`)**

- **Agents get it only once something was left out or summed up.** Before that, they can still read everything.
- **It finds only what that agent has heard,** and never thoughts. It searches by words, and by meaning as well if the
  search model is there.
- **It is in `hobha-server`,** because `hobha-tools` knows nothing about conversations.
- **`0006_recall.sql`** makes sure that each message is prepared for the search only once.

**New dependencies**

- **`cap-std`** opens files only inside of one folder. Checking a path first and opening it later leaves a gap between the
  two, and links make it hard to get right.
- **`url`** takes addresses apart. It is what `reqwest` uses, so both read an address in the same way.
- **`tauri-plugin-opener`** opens the folder in the system's file manager. The page can only name a conversation, never a
  path. The plugin's own commands are not allowed for the page (SEC-07).
- `hobha-tools` now also uses `reqwest` and `encoding_rs`, which the project had already.

## 2026-12-27: Tools and permissions (M5.3)

**The owner's decisions**

- **`read_document` came forward from M5.4**, so that there is a tool to try by hand.
- **"Ask me first" waits two minutes.** No answer counts as a no, and the agent goes on. The user is asked even when only
  listening. Whether the conversation's time runs meanwhile follows the setting for waiting. When that time is up, an
  open question counts as refused.
- **A saved agent brings its grants along, but never a dangerous one** (TOOL-03). `write_file` and `bash` are allowed anew
  in each conversation. The local API refuses to save such a grant.
- **New agents begin with Allow for `read_document` and `recall`,** and with "Ask me first" for `web_search` and
  `fetch_page`.
- **A model that cannot use tools takes part without them,** and the chat and the grid say so.
- **An agent keeps what its own tools gave it** in later turns, shortened, until space gets tight. Others never see it.
- **At the cost limit there are no more tools in that turn.** The agent only finishes its answer.
- **The address for approvals names the conversation,** because a call's number is unique only in there.
- **The log that outlives a conversation keeps no content:** only the time, the tool, the agent and the decision.

**How a permission works**

- **There is one way to a tool.** `GrantPolicy::check` gives a `Granted` for one call with exactly that input. Its fields
  are private, it cannot be copied, and running the tool uses it up. So code that skips the check does not compile.
- **The check comes right before the tool runs.** A new "Deny" counts at once and stops a tool that is running. A tool
  that is newly allowed comes with the next turn, because the services want the beginning of a request to stay the same.
- **A tool name that a model made up is refused,** and the call is in the events and in the log. So is a call that comes
  when the model has to answer: without any tools, after 8 calls, or when time, money or room has run out. The turn
  is over by then, so the model never gets an answer to such a call, and later prompts leave it out.
- **No address runs a tool.** The page can only change grants and answer an open question.

**How a turn works now**

- **A model is asked, gets its results, and is asked again,** at most 8 calls long (TOOL-09). Several calls in one reply
  run one after the other, so that the user sees one question at a time.
- **The thinking setting stays the same for a whole turn.** Before, a change counted from the next request.
- **A result takes at most half of the room that is left.** What a model says and thinks between its calls counts as well.
  So one that thinks a lot may get fewer calls. If the service still says "too long", the results are left out.
- **Results are marked as quoted text** (SEC-03), with `>` before every line, like files.
- **Prompts still only grow within a turn** (CTX-06), so the cache keeps working, and Claude's check of its own thinking too.
- **Nothing runs twice.** A retry only asks the model again. If Hobha closes during a question, the turn is cancelled.

**Smaller things**

- **`hobha-tools` knows nothing about conversations.** The orchestrator and the server now depend on it.
- **`hobha-llm` uses `uuid`** for calls to which a service gives no number, as Gemini can. It is not a new dependency for
  the project.
- **`0005_grants.sql`** adds the grants to saved agents. `tool_grants` has what a conversation began with, and later
  changes are events, like the settings.
- **`hobha-cli` has no tools.** There is no place in it to ask the user.
- **"Allow" and "Refuse" look the same, and wait 0.4 seconds.** The next question can take the place of the last one, and a
  double click must not answer both.

## 2026-12-27: What agents read, and summaries (M5.2)

**The owner's decisions**

- **An agent reads at most 32,000 tokens in one turn** (about 50 pages), or less if its model cannot read that much. The
  user can change the number for each agent. Without a limit, a long conversation costs more with every turn.
- **Files go in whole if they take at most a quarter of that limit.** The PRD said a quarter of what the model can
  read. For a model that reads a million tokens, that would be 250,000 in every turn.
- **The user can choose the model that writes summaries.** Without a choice, it is the cheapest one that is in the
  conversation already, so nothing is sent to a new service. Its cost counts towards the cost limit (RUN-09).
- **Agents name their sources from now on** (CTX-05). They write `[3]`, and the chat shows "report.pdf, page 3".
- **If there is no summary, the conversation goes on.** That agent does not get the oldest messages, and the chat says so.

**How many tokens a text has**

- **It is an estimate, on the high side.** Each service counts in its own way, and most do not say how. The estimate was
  compared with real counts for 13 texts in many scripts, and for code. It was never lower: 1.02 times the real count
  for German, and 2.03 times for Russian. So an agent may get less than would fit, but not more.
- **If a service still says "too long", Hobha halves the prompt once** and asks again. If that fails too, the turn fails.
- **`model_sizes.toml` says how much each model reads.** The numbers are from the services' own pages and, for OpenAI and
  Google, from OpenRouter's list. For any other model, Hobha assumes 8,000 tokens. If the user sets a number for such an
  agent, that number counts.
- **Ollama is asked.** Its page for a model says what the model could read, such as 131,072 tokens. But Ollama often
  loads it with only 4,096, and then cuts off the beginning of a longer prompt without a word. Only the list of loaded
  models has the true number, so Hobha has the model loaded first.

**What the prompt looks like**

- **The parts that stay the same come first** (CTX-06): who the agent is, the terms, whole files, then the thread. Places
  found for this turn, and "it is your turn", come last. For Claude, the mark for the cache stands right before
  them, because everything after a change has to be paid for again.
- **Text from files is always marked as quoted** (SEC-03), with `>` before every line, like the words of other agents.
- **Hobha searches with the topic and the three newest messages.** If the search model does not answer within 5 seconds,
  it looks only for the same words.
- **Every page has one number for the whole conversation.** So `[3]` means the same for every agent. A number that a model
  made up is not shown as a source.
- **The instruction about sources has no example.** It said "such as [3]", and Llama 3.2 then wrote `[3]` in a talk about
  a single file. Without the example, seven of eight answers of two local models named the right source.
- **When it gets tight, old thinking goes first.** The data that a model gets back about its own earlier thinking is large.
  Next come summaries. An agent only gets one if the whole thread does not fit into its own limit.
- **The newest messages always stay,** also when a summary is made.
- **One summary serves everyone.** The next agent may have one message more than the one it was made for. It still takes that
  summary, as long as a fifth of its room stays free. At first Hobha asked for more free room, and a test showed that
  three agents then caused a new summary before every turn.
- **A summary never loses what is new.** Models write the old part first. In a trial, an answer was too long, Hobha cut its
  end, and the second summary was the same as the first. Now the first sentences go instead. A summary that adds
  nothing counts as failed, and then the chat says so. How many words Hobha asks for depends on the language, because
  a Hindi or Russian word has more tokens than an English one.

**Smaller things**

- **`0004_reading_limits.sql`** adds the limit to saved agents and to the agents of a conversation.
- **The orchestrator now uses `uuid`** outside its tests as well, for the names of providers and files. It is not a new
  dependency for the project.
- **`hobha-context` is optimised in test builds too.** Its tests count hundreds of long prompts.
- **A summary may take three minutes, and is tried twice.** Meanwhile the user can write, pause or stop as always.

## 2026-12-27: Documents and the search in them (M5.1)

**The owner's decisions**

- **Files are read when they are chosen,** and belong to a conversation once it is created. The PRD had an address that
  attaches files to a conversation that exists already. Section 10 now has the new addresses.
- **Agents do not read the files yet.** That comes with M5.2, and the screen says so. Until then the user can try the
  search.
- **Web links come with M5.4,** together with the protection for addresses.
- **The same file is stored once,** and goes away with the last conversation that uses it. Files of a conversation that
  never began go away at the next start.
- **At most 20 files of 50 MB each.** Scanned files hold only pictures, and Hobha says that it cannot read them.
- **The search model is not in the installer.** Hobha asks once and then downloads 135 MB. Without it, the search finds
  only the same words.

**How it works**

- **A separate process reads each file.** Hobha starts itself with the hidden argument `--read-document`. A broken PDF
  can crash the library that reads it or keep it busy forever; there is a test for each. The process gets the file and
  its kind, never its name. It has two minutes and 1 GB of memory, because a small file can unpack into many gigabytes.
  There is only one at a time.
- **Two repairs for PDF files,** in `pdf.rs`. `pdf-extract` misreads the widths of letters in files from browsers, and
  made "Str aße" of "Straße". And a PDF keeps some Hindi and Assamese vowels where they are drawn, before their letter.
  In the middle of a word this cannot always be known, and a few joined letters are missing in the file itself. The same
  text as DOCX, HTML or text is read without a mistake.
- **The same letter is always the same sign,** in files and in questions. "ö" can be saved as one sign or as two, and a
  PDF may have "fi" as one.
- **Pieces have at most 1200 bytes and repeat up to 200 of the one before.** They never go over the end of a page, so
  that a piece can say its page number (CTX-05).
- **Two searches, one ranking** (CTX-02). In the search for words, a word counts more if few pieces have it. Postgres's
  own points do not know that, and in a whole question "the" and "is" would decide. Both lists are joined by their
  places only ("reciprocal rank fusion"), because their points cannot be compared.
- **The search for meaning compares every piece of the chosen documents,** without the index. The index looks among all
  documents, and may then find nothing of the chosen ones. For 10 MB of text this takes 0.03 seconds, and the search for
  words 0.2.
- **The words are not changed to their basic form,** because that needs to know the language. "Guarantee" does not find
  "guarantees" by words. Chinese has no spaces, so there only the search model helps.
- **The search model runs in a process of its own** (`--search-model`), which ends after two minutes without work. It
  needs about 650 MB of memory. Inside of Hobha, ONNX Runtime did not give all of it back: after opening and closing the
  model six times, 1.3 GB were in use. And if the model crashes, Hobha goes on.
- **The document tables are from the first migration.** `0003_documents.sql` adds the order of the files, and indexes
  that make deleting fast.

**The search model**

- **`multilingual-e5-small`, in the small version** (118 MB instead of 470). Both were tried with 24 questions in seven
  languages, hidden among 157 pieces of our own documents. The rule was fixed before: the small one wins if it finds at
  most one answer fewer among its first three. It found 19, and the large one 18. It needs 0.7 GB of memory instead of
  1.3, and 9 to 17 minutes for 10 MB of text on the owner's computer, instead of 28.
- **Fixed files.** Each address names one state of the files at Hugging Face, and each file must have the size and the
  SHA-256 checksum in `files.rs`. The page of the small version names no licence. The original is under the MIT licence.
- **`cargo run --release -p hobha-embed --example compare` repeats the comparison.** It is not a test, because tests
  never use a real model.

**ONNX Runtime must not report to anybody**

- **Microsoft's own files for Linux and macOS do.** They give the computer an ID, keep a small database in the user's
  folder, and send events to Microsoft. A trial here tried to reach a server, and the sandbox stopped it. Turning this
  off through the library is too late, because a first event may be gone already.
- **So Linux and macOS use the build of the `ort` project,** which has no such part. It becomes a part of Hobha.
- **Windows uses Microsoft's file,** next to Hobha, from `scripts/get_onnxruntime.py`. It has no such part. It can only
  tell Windows itself, and Hobha turns that off. The build of the `ort` project would need files at the start that not
  every computer has, and then Hobha would not open at all.
- **Check all of this again before changing the version:** search the files for `events.data.microsoft`,
  `OneDsTelemetry` and `OneCollector`.
- **There is none for a Mac with an Intel processor.** The owner's Mac has an M4.

**New dependencies**

- `pdf-extract`, `zip`, `quick-xml`, `scraper` with `ego-tree`, and `encoding_rs` read PDF, DOCX, HTML and older texts.
  `lopdf` only makes PDF files for tests; `pdf-extract` uses it too.
- `fastembed` runs the model, with `ort` for ONNX Runtime. `ort` is a preview version, and `fastembed` needs exactly
  this one. Only `hobha-embed` knows them. Everything else uses the traits `SearchModel` and `Embedder` in
  `hobha-context`, so they are easy to replace.
- `cap` limits the memory of the process that reads files, and `flate2` makes such a file for its test.
- `unicode-normalization` makes one sign of the two for "ö". Other crates here use it already.
- `sha2` makes the checksums.

## 2026-12-27: Themes for the room (M4.7)

**The owner's decisions**

- **Four rooms: Simple, Living room, Sci-fi and Horror** (STG-10). A new installation starts with the simple one, which
  looks as before.
- **Furniture that is in the way is hidden:** while the camera is inside of it, or while it stands between the camera and
  someone at the table.
- **Only walls and corners are dark.** The table has the same light in every room, so that nobody disappears.
- **The flat view stays as it is,** because its job is to be clear and fast.
- Horror is spooky, but without blood, sudden scares or flashing light.

**How it works**

- **A theme is one description** (`theme.ts`): the colours, the light, and a function that puts the furniture into the room
  (`rooms/`). Seats, the shape of the table and the limits of the camera are not part of it.
- **Everything is simple shapes in code,** joined into 20 to 30 pieces for each room. There are no new packages. The
  only picture file is the drawing below. It comes with the app, so the content security policy stays as strict as it is.
- **What hangs on a wall is at most 0.8 m deep.** The camera always stays that far away from the walls, so these things can
  never be in its way. Only what stands free has to be hidden at times.
- **Lamps, candles and screens are bright colours and not real lights.** Real ones would cost speed for every dot, and
  would make the creatures look different in each room.
- **One moon and one sun** (owner's decision): only one window in Horror shows the moon, and only one in the living room
  the evening sun.
- **The owner's own drawing hangs in the living room** (`assets/pictures/sketch.jpg`, read by `pictures.ts`), as they
  wished. It is the only picture file on the stage. The file is a smaller copy of the scan, in which a name and the marks
  of four brands are painted over (STG-15). The stage reads it before it opens, and only for this room. If it cannot be
  read, the frame holds an empty paper.
- **In Horror hangs a ghostly lady** with long hair and glasses, cut out of flat shapes in code (`rooms/portraits.ts`).
  She is made up: the repository is public, so it shows no real person without their consent. No photo is in the
  repository.
- **Nothing in the rooms moves.** So nothing has to be drawn during a pause, and "less movement" stays true.
- **Furniture throws no shadow,** because shadows are drawn only around the table.
- **The choice is on the Settings page,** and is saved with the others (`room`), so there is no migration. Older settings
  get the simple room.
- **The conversation in the window remembers its camera,** until another one takes its place or the page is loaded again.
  The room is opened again after a look at the settings, and showed the whole table then. Now the camera also stays
  where it was after another quality, which M4.6 did not do.

**Tests for each room:** at most 40,000 triangles, everything inside of the room and away from the seats, nothing hidden in
the first view and in the close-ups, and the same light as in the simple room.

- **Every creature stands out from floor, carpet and walls.** The test compares their main colours with the numbers of
  Oklab, where black and white are 1 apart: at least 0.11. The simple room is not tested for this. Its carpet is only
  0.05 away from Pebblepuff, but the owner has approved that room, and the dark outlines help.

**Measured in the real window on Windows,** with all eleven figures, integrated graphics, and without the usual limit of 60
pictures per second:

| Pictures per second, High | Simple | Living room | Sci-fi | Horror |
|---|---|---|---|---|
| 1072 x 815 on the page | 335 | 286 and 302 | 291 | 298 |
| 1642 x 1012 | 243 | 213 | 217 | 220 |

- The furniture costs 9 to 15% of the speed. Horror on Low reached 578 in the large size.
- A room was open again after 0.2 to 0.3 seconds, and the camera was where it had been. The content security policy blocked
  nothing, and nothing was drawn during a pause. **Not tried:** a computer that is really slow, a Mac, and a normal Linux
  computer.

**The chat lost the newest words when it got narrower** (UI-02). The same text then needs more lines, so the end moves away,
and Hobha took that for the user scrolling up. In a hidden browser that happened in 30 of 30 tries when the chat was dragged
narrower, and in none of 30 after the repair. Now only a move upwards in a list that kept its size counts
(`follow.svelte.ts`). The thoughts use the same code. A narrow window hides the chat while it shows the stage, and the
browser then forgets where the list was. Now whoever was reading finds the same place again.

## 2026-12-27: Quality settings and the simple view (M4.6)

**The owner's decisions**

- **High is the quality at the beginning** (STG-07), because it reached 60 frames per second on integrated graphics.
- **Hobha only suggests a lower quality,** and never changes it by itself.
- **"Less movement" is a setting** (UI-07): "as my computer says", which is the default, or "always". The 3D room stays, but
  nobody waves or turns, and the camera does not glide.
- **Linux still starts with the flat view** (STG-08). A note says once that 3D can be tried. After that, Hobha remembers.

**The three qualities.** Creatures, faces and movements are the same in all of them.

| | Outlines | Shadows | Dots for each dot of the page | Smooth edges |
|---|---|---|---|---|
| High | yes | soft | up to 2 | yes |
| Medium | yes | simple | 1 | yes |
| Low | no | none | 1 | no |

**How it works**

- **Another quality opens the room again.** Smooth edges can be chosen only when a room is opened, and one way for all
  three is simpler than two. The camera then shows the whole table again.
- **High looks as before.** three.js has replaced the kind of shadows that M4.2 asked for (`PCFSoftShadowMap`) with
  `PCFShadowMap`, and used that one already. Now it is asked for by its name, so three.js no longer complains.
- **A room is slow if it draws fewer than 25 pictures in each of five seconds, one after another** (`pace.ts`). 30 are
  fine, because laptops that save power often draw only that many. Not counted are the first three seconds, a pause, a
  hidden window, and everything before a gap of a second. So a computer that needs more than a second for one picture
  gets no suggestion.
- **Notes stand above the view and not over it.** The view gets a little lower. Over it, they covered the bubble.
- **"Leave it" counts until Hobha is closed.** It is not one of the choices that are remembered.
- **Look, quality and movement are in the settings that existed already,** so there is no migration. Settings from before
  get the defaults. A request that leaves one of them out is refused, so that nothing is changed unnoticed.
- **All settings are saved together, so the page saves them one after another** (`choices.svelte.ts`). Otherwise two
  quick choices could undo each other.
- **If 3D cannot be opened, that is not saved.** It may work the next time, and the user did not choose the flat view.
- **On the flat view, everyone has a small sign with a word** for what they do. It uses the same rules as the 3D room
  (`moods.ts`). The signs for tools (Phase 5), and for firing, hit, silenced and eliminated (Phase 6) are ready.
- **The bubble on the flat view never covers its speaker,** if there is room for both. It may cover a neighbour for a
  moment, as in the 3D room.
- **In the 3D room, the bubble goes below the speaker's name** if there is no room above it or beside it. On a small stage,
  it covered the name.
- **After a change of size, the room is drawn at once.** The new size empties the picture. In the real window, the room was
  blank for a moment when the hint appeared.

**Measured in the real window on Windows,** with all eleven figures and without the usual limit of 60 pictures per second:

| Pictures per second | High | Medium | Low |
|---|---|---|---|
| 1072 x 815 on the page | 314 | 382 | 683 |
| 1642 x 1012 | 219 and 234 | 238 | 614 |

- **Low helps most.** Medium helps little on a normal screen, and more on a fine one: in the first row, High drew 1072 x 815
  dots and Medium 858 x 652.
- The hint came 8 seconds after the room was made slow on purpose, and not before. The content security policy blocked
  nothing, and nothing was drawn during a pause. **Not tried:** a computer that is really slow, a Mac, and a normal Linux
  computer.

**No new packages.**

## 2026-12-27: A realistic look comes later (STG-16, M9.5)

**The owner's decision:** the creatures also get a realistic look, close to pictures that the owner made. It is a
milestone of its own, after Phase 9 and before the release.

- **Why later:** nothing in Phases 5 to 9 needs it. The movements are separate from the models, so most of them can be
  used again. Faces, the movement of the mouth and the light in the room will need new work.
- **Why after recording (Phase 8):** speed is the main risk, and it can then be measured while Hobha records.
- **What a trial on 2026-12-26 showed,** outside the project: fur, metal and stone are possible with the models of today.
  Fur took about 19 times as much drawing for each creature. Its speed was not measured.
- **The drawn look stays** as a choice for slower computers.
- **The owner's pictures are not in the repository.** Nothing is uploaded to a service before the owner agrees.

## 2026-12-26: All creatures and the user finished (M4.5)

**The owner's decisions**

- **Pebblepuff's crystals sit on its shoulders and back** and are uneven. Two of them looked like the ears of a cat when
  only the outline was visible (STG-12).
- **The user's picture in the chat comes from the model,** like everyone else's. So all drawings of heads are gone, and
  one component shows them all. The model was made from the figure of M4.2. No photo is in the repository.
- **All nine new designs are approved** (STG-15).

**How it works**

- **`lives.ts` says how every creature moves,** once for the model and the simple shapes, because both have parts with
  the same names.
- **Stone, ice and bolts are closed shapes with flat sides and a narrow strip along each edge** (`solid`). The tool for
  soft shapes makes ragged edges there, and separate sides would leave gaps in the dark outline.
- **Wires, glasses and the veins of leaves are thin tubes** (`tube`). They were lost between the triangles otherwise.
- **To stay unlike well-known characters** (STG-15): Voltkit has a badger's stripe and a loop of wire, and neither red
  cheeks nor lightning. Dewdrop has an otter's throat and tail, and neither a frill nor the tail of a fish.
- **A test checks that all eleven have a model.** Without a file, the simple shapes would be used without a word.

**Measured in the real window on Windows** with integrated graphics: 60 frames per second with all eleven figures, at
1072 x 815 and at 1642 x 1012. The room opened 0.4 seconds after "Start", with all models read. The content security
policy blocked nothing, and nothing was drawn during a pause. **Not tried:** the 3D room on a Mac, and on Linux.

**No new packages.** 9,850 to 14,882 triangles each, of 15,000 allowed, and 137,642 together. All files: 5.0 MB.

## 2026-12-26: Finished creatures from Blender (M4.4)

**The owner's decisions**

- **The movements stay in the code of the stage,** and are not stored in the model files. So they are the same for all
  creatures, blend into each other, and follow the setting for less movement (UI-07).
- **The page may read files of the app itself:** `connect-src` in the content security policy now has `'self'`. Without
  it, no model can be read. Nothing from the internet is allowed by it (SEC-07).
- **The chat shows the heads of the finished models.** The others kept their drawings until M4.5.
- **Emberling and Petalmoth are approved without changes** (STG-15). The other eight got the same style in M4.5.

**How it works**

- **`assets/blender` has one script for each creature,** and `sculpt.py` and `figure.py` for all. `build.py` says how to
  run them. The finished files are in the repository, so Blender is needed only to change a creature.
- **A creature is described with soft shapes that melt into each other,** and the script finds the surface around them.
  Blender's own way of joining shapes gave rough colour borders and no control over the number of triangles.
- **Thin shapes such as wings are cut out flat first** and then made solid. Their outline was ragged otherwise.
- **The files have no pictures in them.** three.js would read those through `blob:` addresses, which the content security
  policy forbids. So the colours are in the corners of the triangles, and faces are still drawn in code (M4.2).
- **All bones point straight up,** so the angles that move the simple shapes also move the models. A test checks it.
- **The head is a piece of its own,** because it turns by up to 72 degrees. One skin would twist at the neck.
- **If a model cannot be read, the simple shapes are used** for that creature, and the others are not touched by it.
- **`ui/heads/make.mjs` draws the heads for the chat** with the code of the stage, in a browser without a window. It has
  to be run again after a model has changed.
- **The eyes of someone who speaks are open wider** than in M4.2. On the finished faces they looked annoyed.

**Measured in the real window on Windows** with integrated graphics: 60 frames per second with ten finished creatures and
the user, at 1072 x 815 and at 1642 x 1012. An avatar can be used only once, so for this the test window was told that all
ten look like these two. The content security policy blocked nothing. **Not tried:** a Mac, and Linux.

**No new packages.** Triangles: Emberling 14,704 and Petalmoth 14,696, of 15,000 allowed. Files: 0.5 and 0.6 MB.

## Replay, catching up and export (M4.3)

- **A replay is the same conversation in the window, filled again from its events** (HIST-06), not a copy with rules
  of its own. So it cannot end differently from the real one. Jumping back means beginning again, up to that place.
- **Waits are cut to 60 seconds** (owner's decision), so that a night in which Hobha was closed does not take a night.
  This also cuts a turn that took longer. A replay begins when the conversation was started.
- **When each word came is not saved, so that part of a replay is made up.** At least a quarter of a turn is shown as
  thinking, then the words come evenly, 40 letters a second or faster if there was less time. The messages, their
  order and the times of turns are real. Saving every word would make the database many times larger.
- **The last words stay in the bubble for 4 seconds** (STG-04), or until the next words. Before, a short answer was gone
  at once, because the next turn begins right after it. This is left out for old messages when a conversation is opened.
- **The stage has no list of things to show one after another** (STG-06). It is always told only what is true now, so
  after falling behind it is up to date at once. A test sends 40 turns at a time.
- **Export is written by Hobha, not by the page** (HIST-07, SEC-07). The page sends only the number of the conversation,
  so it can choose neither what is written nor where. That is the second thing it may ask the app for, and there is
  no address for it in the local API.
- **New dependency: `tauri-plugin-dialog` 2.9.0**, Tauri's own part for the "Save as" window. It brings `rfd` and
  `tauri-plugin-fs`. The page has no permission for either. It also puts a small script into the page that replaces
  `alert` and `confirm`; Hobha uses neither, and must not begin to.
- **The file has everything that a person can read**: messages with names, and all events with thoughts. Left out is what
  is marked as internal, also what is added later. It has a `version`, which goes up when a field is renamed or removed.
  Why a model did not answer is left out too: that text comes from outside, and can have the address of a service in it.

## Creatures, faces and speech bubbles (M4.2)

- **The room is a rectangle** of 28 by 24 metres with four walls (owner's decision), not round as in M4.1. The
  camera is held inside for each direction by itself.
- **One description holds the colours and the light** (`ui/src/stage/theme.ts`), so that a theme (M4.7) can be
  another description. The seats and the limits of the camera are not part of it.
- **The creatures are simple shapes in code** (`cast.ts`). The stage only knows `Creature`, with its height,
  `live()` and `dispose()`, so a finished model can take its place (M4.4). Shapes that move together are joined into
  one piece, which keeps the work for the graphics card small.
- **A test measures the width** of every creature in every state, also with the head turned: less than 1.1 m
  (STG-03). Another compares the shapes of the heads at 40 pixels. It finds heads that are too alike, but only the
  owner can judge whether they are recognisable and original (STG-12, STG-15).
- **One sheet of 16 pictures holds a face**, ten for the eyes and six for the mouth, drawn in code when a creature is
  made. No picture files are loaded, so the page's content security policy stays as strict as it is.
- **The user's figure has glasses, a beard and an open jacket** (owner's decision), in 3D and as the small picture in
  the chat. It is the same for everyone who uses Hobha.
- **Until there are voices (Phase 7) the mouth moves while words arrive**, not with the loudness.
- **Four states cannot happen yet**: using a tool (Phase 5), and firing, hit and silenced or eliminated (Phase 6).
  Their poses and faces are there, and were checked with pictures.
- **Everything is drawn all the time only while a conversation runs.** Otherwise the stage stops after the last
  movement. With less movement (UI-07) only faces and light change: no arm and no head moves for a
  turn, also not to look at the speaker.
- **The bubble is a part of the page, not of the 3D picture**, like the names. So its text is sharp, always faces the
  user, and can never be HTML. It is moved inwards at the edges, goes beside the speaker's name where
  there is no room above it, and may cover a neighbour for a moment. If the speaker is not in the picture, it says
  the name.
- **3D is the first look on Windows and macOS, the flat stage on Linux** (owner's decision, STG-08).

## 2026-12-26: Themes for the room (planned for M4.7)

**The owner's decisions**

- **The room around the table gets themes,** like an operating system: a living room, sci-fi and horror. The room of
  M4.1 stays as the simple one. STG-10 is no longer left for after v1.0.
- **They come after M4.6, as M4.7.** Then the creatures are finished, and it is known how much speed is left. M4.2 only
  puts the colours and the light of the room into one description, so that a theme can replace it.
- **One choice for the whole app,** which can be changed at any time and is remembered.
- **This is also where the objects in the room come,** which the owner wished for on 2026-12-24.

**To watch for**

- PRD section 7.8 allows 250,000 triangles for the whole scene. Eleven finished figures may need 165,000 of them.
- A dark room must not hide dark creatures such as Starlet. Every theme is checked with all ten.
- The themes are Hobha's own designs (STG-15), because the window may be streamed.

## 2026-12-26: The room, the seats and the camera (M4.1)

**The owner's decisions**

- **A "3D / Flat" switch on the stage, with Flat as the default until M4.2,** because the speech bubbles come only then.
  Flat stays afterwards, for computers where 3D does not work. If the room cannot be opened, Hobha goes back to it.
- **A click on a figure jumps to its newest message, and a double click also moves the camera to it.** The chat jumps
  with the double click too. Preventing that would make every single click slower.
- **The user's stool stays when they only listen,** without a figure.
- **UI-07 for the camera is done now:** the arrow keys, `+` and `-`, and no gliding for people who asked their computer
  for less movement.
- **Objects in the room** wait until after M4.5, when it is known how much speed is left.

**How it works**

- **The code of the stage is in `ui/src/stage`,** without Svelte. It is loaded only when somebody opens the room.
- **The room is round.** So there are no corners, and one short calculation (`keepInside`) keeps the camera away from
  the wall, the floor and the ceiling, whatever moved it.
- **The names are part of the page and not of the picture.** So they are always sharp, are read out, and can be reached
  with the keyboard. The one who speaks is marked there until M4.2.
- **The room is drawn only when something has changed.** A still room costs no work.
- **The switch is not saved,** like the width of the chat. The next start begins with Flat.

**Tried in the real window on Windows** on 2026-12-26, with ten agents of a pretend model: turning, zooming, moving,
clicking, the close-up and "Reset view". It ran at 60 frames per second on the integrated graphics, in a picture of
1072 x 815. The page's security rules (SEC-07) blocked nothing. **Not tried:** a real Mac window, and Linux.

**New packages**

- **`three` 0.188.0** (MIT) draws the room (D8). It is the version that spike S2 measured, and still the newest one.
- **`@types/three` 0.188.0** (MIT) describes it for the page check. It is not part of the app.
- **Blender 5.2.6 LTS** is installed on the development computer for M4.4, and is not part of Hobha. It runs from a
  script without a window, so it needs no connection to Claude Code.

## 2026-12-26: A free model for the test of Phase 3 (M3.5)

- **GLM 5.3 at OpenRouter is now in `model_capabilities.toml`** (owner's decision). None of OpenRouter's free models was
  in it. Hobha would have sent them no setting, so the test with four providers would have proved nothing about
  OpenRouter. The PRD has no milestone M3.5; it is only the name of this small addition.
- **It always thinks,** and accepts `low`, `high` and `max`. If it is told nothing, it uses `max`. Hobha has no such
  level, so "as usual" is the most that this model can do.
- **Why this one:** OpenRouter says that the company behind its free version neither keeps nor trains on what it is sent.

**The owner's decisions at the end of Phase 3**

- **The cost limit is checked before each turn, but not before a retry** (RUN-09). A failed attempt rarely says what it
  cost. The PRD is changed.
- **The estimate before the start (CONV-06) is now M9.4.**

**Checked** against https://openrouter.ai/api/v1/models and the page of the model on 2026-12-26. The free models at
OpenRouter change often, so this one may disappear.

**Tried with real models by the owner** on 2026-12-26, in the Windows app: agents from NVIDIA, Ollama, Google Gemini and
OpenRouter at the same time, without a problem. So Gemini and OpenRouter have now answered for real, which M3.1 and M3.2
still list as not tried. Hobha does not show it when a service refuses kept thinking and is asked again without, so
that part stays unproven.

## 2026-12-26: Prices, the cost limit and retries (M3.4)

**The owner's decisions**

- **A cost limit is refused if the price of a model is not known.** A limit that does not count everything is worse than
  none. If a reply comes without its cost after all, the conversation pauses until the limit is removed.
- **The top bar says "at least $0.12" when one price is not known,** instead of hiding the whole amount.
- **Waiting for a rate limit is shown as that, and not as an error** (RUN-11). Agents that share a key do not yet share
  its limit. That comes with M9.1, when several speak at once.
- **No estimate before the start (CONV-06).** No milestone names it, so it is still to be planned.

**Prices**

- **They are in `model_prices.toml`, which is part of the program,** as the services write them: in dollars for a million
  tokens. A model that is not listed has no known price, because a wrong price is worse than none.
- **Whenever a price can change, the higher one counts,** because a limit should rather stop too early than too late.
  DeepSeek costs twice as much at busy hours. Gemini 3.6 and 3.8 Flash cost twice as much from 2027-01-01. The Gemini 4
  models cost up to 1.25 times as much for input from 2027-01-12.
- **OpenRouter says what each reply cost, so Hobha uses that** and not its list of prices, as the plan had said. No other
  service is believed about this, because Hobha does not know what it would mean by the number.
- **NVIDIA's free trial and models on this computer cost nothing.** Models in Ollama's cloud have no known price. Hobha
  cannot see that a Gemini key belongs to the free tier, so it shows what the paid one would cost.
- **The cost is saved with each reply,** in whole millionths of a dollar. A later price changes nothing about old
  conversations. Those from before M3.4 stay "price not known".
- **Input that was reused, and input that was stored, are counted apart.** Anthropic leaves both out of its number for
  the input, and the others do not. The adapters turn both into the same.
- **A whole reply without a count has an unknown cost,** unless its model is free. Otherwise a cost limit would go on
  without noticing.
- **The cost limit is checked before each turn, but not again before a new attempt after a failure.** The PRD says "before
  each model call". The difference is small, because a failed attempt rarely says what it cost.
- **The amount is an estimate.** A reply that is cancelled or breaks off may be charged for, but Hobha does not learn its
  size.

**Retries**

- **An empty account or a spending limit is not tried again,** also when it looks like a rate limit
  (`ProviderError::NoCredit`).
- **If a service asks for more than 60 seconds, the turn is over at once,** with a notice that says how long. Before M3.4
  Hobha asked again after 60 seconds, which was certain to fail. OpenRouter counts failed requests, too.
- **Google writes the time to wait into the answer** and not into its header, so Hobha reads both.

**Claude's cache**

- **Every request to Claude asks to keep the conversation for 5 minutes** (`cache_control`). Storing costs 1.25 times the
  usual price, and reading it again a tenth or less. If a turn takes longer than that, the extra was for nothing.

**Checked** against the pages of the services on 2026-12-26, which `model_prices.toml` names. **Not tried for real:** any
price, Claude's cache, and every one of these errors. The answers in the tests were written by hand.

**Left for later**

- Google does not say yet how a reply will report stored input. When it does, `gemini-4-*` can have its usual price back.
- Prices grow old. A new version of Hobha has to bring new ones.
- CONV-06, as said above.

## 2026-12-26: Thoughts, and prompts that only grow (M3.3)

**The owner's decisions**

- **A model gets its own thinking back already now,** not only once there are tools. Its agent can then build on what it
  thought before. Most Claude models count it as input in every later turn, so long conversations cost more.
- **DeepSeek's is kept, but not sent.** It ignores it as long as there are no tools. With tools it must have all of it, so
  M5.1 has to send it (`with_kept` in `hobha-llm`).
- **Thoughts are shown while an agent is still thinking.** Their label comes with the end of the turn, because only then
  Hobha knows whether they are the thinking itself or a summary.

**How a prompt only grows**

- **"It is your turn" stays where it was,** before each of the agent's own messages.
- **What happens while a model answers comes after its answer in the prompt.** It is saved before the answer, but the
  model had not been sent it. Otherwise a time warning in the middle of a turn would change what came before.
- **The first message is made from the settings that the conversation began with.** That the user joins or leaves is
  told where it happens. So is a new time limit, but only if the agents have been warned about the time before.
- **Lines depend on the saved events alone,** never on the clock. The same conversation gives the same prompt after a
  restart.
- **A turn that failed leaves nothing behind.** No kept thinking depends on it.
- **`Seat::read` decides about all of it,** also about the data for the model. So no other agent can be given it, and an
  eliminated agent gets nothing after the shot (THK-03, ELM-04).

**How thinking is returned**

- **It is saved only with a whole reply.** Data of half a reply would be refused.
- **If a service refuses a request that has kept thinking in it, Hobha asks once more without.** This should not happen,
  but a new version of Hobha that words the first message differently would cause it in old conversations. If the second
  request succeeds, the new data is marked `without_earlier`, and nothing older is sent again, also after a restart. Claude
  accepts thinking only without a gap, so older thinking cannot come back later.
- **OpenAI decides by itself whether to use it.** By its guide GPT-5.6 does, and older models leave it out. GPT-6.1 Sol
  can, but the guide does not say whether it does so by itself. Hobha sends no setting for this.
- **`serde_json` is now used by `hobha-context`, `hobha-orchestrator` and `hobha-testkit` themselves,** for the data that
  is passed on unchanged. The project had it already.

**The drawer**

- **"Not available" is worked out, not saved:** it is every message without a thought. So it is right for older
  conversations as well.
- **There is no `GET /api/sessions/{id}/thoughts`.** The stream of events already has every thought, so a second way
  would only be more to protect. The PRD is changed.

**Checked** against the documentation of Anthropic, OpenAI, Google and DeepSeek on 2026-12-26. **Not tried for real:**
returning thinking, with any service. That needs their keys. The replies in the tests were written by hand.

**Left for later**

- M5.2: a summary of older turns changes what comes before later thinking. That thinking must then be left out.
- LIV-06: while recording, the drawer stays closed unless the user wants it.
- Claude reuses its work on a prompt only if a request asks for it. Done in M3.4.

## 2026-12-26: Switching thinking off (M3.2)

**The owner's decisions**

- **An agent has five choices:** as the model usually does, off, low, medium and high. The form offers only those that
  make a difference for its model.
- **Hobha asks Ollama what a model can do.** Models on this computer have any name, so the file cannot list them. No
  other service is asked.
- **Summaries are asked for when the model will think.** Anthropic says that they cost nothing extra. Google offers
  them in its free tier as well and names no price for them. OpenAI's guide says nothing about their price.

**How it works**

- **Only one function turns a choice into a setting,** just before the request is sent (`Plan::new` in `hobha-llm`). So
  no other code can send something that a model refuses (THK-06). The rest of Hobha only says "off" or "low".
- **`model_capabilities.toml` is part of the program** (THK-07). A name must match exactly, apart from a date at its
  end: GPT-5 and GPT-5.1 accept different values. A model that is not in the file is sent nothing, not even a wish for a
  summary, and the page says so.
- **"Off" for a model that always thinks is its lowest level.** A level that a model does not have changes nothing.
- **"Off for all" is a setting of the conversation.** The agents' own settings are never changed, so they come back by
  themselves (THK-05). It is read when a turn begins.
- **OpenAI may refuse summaries to organizations that it has not verified.** Hobha then asks again without one, and
  remembers that until the conversation is opened again. Otherwise no turn would succeed.
- **The two Inkling models count as models that always think** at NVIDIA. It lists `none` for both, but both went on
  thinking. The owner's test of `inkling-2-mini` gave 518 and 645 letters of thinking, after 839 without the setting.
  OpenRouter says the same about `inkling-2-small`, but that thinking can be turned off for mini. That is not tried.
- **`toml` and `tokio` are now used by `hobha-llm` itself.** The project had both already.

**Checked** against the documentation of each service on 2026-12-26. **Tried with real models:** Ollama, and
Nemotron 3.5 Lightning at NVIDIA by the owner. The switch stopped the thinking of both. **Not tried for real:** the level
`minimal` at NVIDIA, and every other service.

**Good to know**

- A provider for Ollama that was added before M3.1 is saved as "another service", so Hobha does not ask it, and
  the switch does nothing for its agents. The service of a saved provider cannot be changed: add Ollama as a new one
  in Settings, and choose it for the agents.
- OpenRouter tells for each of its models what it accepts. Hobha could ask it as it asks Ollama, if the owner wants that.

## 2026-12-26: All model providers (M3.1)

**The owner's decisions**

- **Adapters can already receive and return what a provider needs back (THK-04), but Hobha does not send it
  before M3.3.** The newest Claude models refuse a request if anything before their earlier thinking has changed.
  Hobha's prompt changes at every turn, because "It is your turn" is added at the end and is gone the next time.
  Without tools no provider requires the data, so nothing breaks until then.
- **OpenAI is asked not to keep the replies** (`store: false`). It would otherwise keep each for at least 30
  days. This changes neither the price nor OpenAI's prompt cache. Its logs against abuse stay, usually
  for up to 30 days.
- **The keys of the other providers come later.** Until then only NVIDIA and Ollama are tried for real.

**How it works**

- **One type, `Provider`, talks to every service,** and four small files know the four formats (LLM-02). So all
  rules that keep a key safe are in one place, and the same tests run for every service (SEC-01).
- **A reply is kept whole and exactly as it arrived,** not only its thinking. OpenAI and Google want it like that.
  It is marked with its service and model, and no other model is ever sent it.
- **A summary is not the thinking itself** (THK-01). They are different kinds of item, because Hobha saved every
  thought as "Raw", and saved events never change. OpenRouter marks most summaries. Claude and Gemini
  models show nothing else, so there they always count as summaries.
- **Thoughts are read from `reasoning_content` and from `reasoning`,** which Ollama and OpenRouter use.
- **Anthropic wants a limit for every reply,** thinking included. Hobha sends 32,000 tokens; every model
  Anthropic offers allows at least 64,000.
- **Google's key is sent in a header,** never in the address, although both work. The name of a model becomes part
  of the address there, so it is written in a way that cannot lead anywhere else.
- **Hobha knows the addresses of eight services.** An address in a request for one of them is ignored, so a key
  cannot be sent elsewhere. Providers saved before stay as they are.

**Checked** against the official documentation on 2026-12-26. **Tried with real models:** Ollama in three formats (its
own, OpenAI's and Anthropic's), also with a model that thinks. NVIDIA by the owner, with `inkling-2-mini` and Nemotron
3.5 Lightning; `inkling-2-small` stayed silent for 120 seconds. **Not tried for real:** OpenAI, Anthropic, Gemini,
DeepSeek, MiniMax and OpenRouter themselves. Their replies in the tests were written by hand.

**Left for later**

- Since GPT-5.6, writing to OpenAI's prompt cache costs 1.25 times the usual price. OpenAI also answers an empty account
  like a rate limit. Both are taken care of in M3.4.
- MiniMax does not say where its older model `MiniMax-M3` puts its thinking. If that is in the answer itself,
  the other agents would read it (THK-03). Try it before using that model.
- MiniMax has another address for the United States. It can be added as "Another service", but then the thinking is
  not kept for it.

## 2026-12-25: The library (M2.5)

- **An old conversation opens beside the running one,** in the Library and only for reading. The running one
  keeps its own screen, its stream and its Stop button (HIST-04, RUN-06). When nothing runs, a paused
  conversation or one that never started opens in the conversation screen itself, where it can go on.
- **Search looks for parts of words,** in capital or small letters: "phone" also finds "smartphone", and it
  works for languages that write no spaces. All words must be in the topic, or all in one message. This reads
  every message instead of using the index from M1.2, which only knows whole words. With 80,000 messages it
  took 0.19 seconds.
- **The length in the list follows the same rules as the clock.** Each conversation is worked out from its
  events, 50 at a time. A second copy of those rules in SQL could give another number than the top bar. A page
  of 50 long conversations took 0.7 seconds in a build without optimisation.
- **A running conversation cannot be deleted** (HIST-08). The database checks it as well. A paused one can
  still be open in the backend, so it is closed first and cannot write into what is being deleted.
- **Delete also takes the after-talks,** because they are about that conversation. The box for recordings
  comes with recordings (M8.1).
- **Reading many conversations does not fill the memory.** Whatever nobody watches or runs is forgotten when
  the next one is opened. This was left open in M2.1.

- **The window draws once for everything that arrives within 16 milliseconds.** Before, it drew after each
  message, and an old conversation with 500 messages took 5.4 seconds to open. The target is 1 second.

**Left for later:** thoughts (M3.3), tools and documents (Phase 5), after-talks (M6.4) and recordings (M8.1)
in an old conversation, and replay (M4.3).

**Export (HIST-07) comes with replay in M4.3, as JSON.** The PRD had it in no milestone. Both work with
finished conversations. The owner wants JSON, so Markdown, which the PRD also named, is left out.

## 2026-12-25: The conversation screen (M2.4)

- **The stream belongs to the app, not to the screen.** Half-typed text, the words that are being written and
  the Stop button survive a look at Agents or Settings. On those screens Stop is in the header (RUN-06).
- **Only one conversation runs at a time in the window.** Another one could otherwise go on, and cost money,
  without a Stop button. A paused one does not stand in the way.
- **The backend says how long a conversation has been running** (`running_ms`, `clock_runs`), and the page
  counts on from there. The rules for pauses and for waiting are thus only in `hobha-domain`.
- **Tokens instead of a price.** Prices come with M3.4. Until then the top bar says "price not known", because
  `$0.00` would be wrong for a paid model (UI-03).
- **The question before Stop** can be turned off in the question itself, and on again in Settings. It is an
  app setting (`confirm_stop`), not one of the conversation (RUN-06).
- **What the user writes or picks during a turn is shown at once as "joins after this turn"**, because it is
  saved only when the turn ends (RUN-04). If sending fails, the text goes back into the box.
- **"+5 minutes" adds to the limit there is.** After a clock time that has passed it counts from now (RUN-07).
- **The stage is flat until Phase 4,** with the seats of STG-03 and the last 140 characters in the bubble
  (STG-04). The bubble lies on the table, joined to its speaker by a line, because above a head it was cut off
  at the top or covered a neighbour. A click on an avatar jumps to the newest message; it does not filter (UI-05 allows either).
- **Messages are plain text.** Markdown would need a library that cleans it (SEC-06), and no milestone asks for
  it yet.
- **The workspace lists `crates/hobha-*`,** not `crates/*`. The sandbox of Claude Code can leave an empty
  folder in `crates/`, and Cargo then refused to work.

## 2026-12-25: New conversations, saved agents and keys (M2.3)

**Keys (SEC-01)**

- **A key can be set and never read.** The database has only the name of its keychain entry, such as
  `provider-` and a random number. The API and the page only learn whether there is one, and the page
  forgets it as soon as it is saved.
- **A key belongs to one address.** When a provider gets a new address, its key is deleted first, because it
  would otherwise be sent to a stranger. NVIDIA's address is fixed in the code. Addresses with a password, a
  question mark or a `#` in them are refused, because those can hold secrets.
- **A whole pasted address works too.** Providers often show it with `/chat/completions` at the end, which
  Hobha adds itself. Quotation marks around the name of a model are left out as well. The owner's first
  test failed over both.
- **A model that stays silent is not called unreachable.** On NVIDIA's free trial some models took the
  request and sent nothing for two minutes, while another one answered. The message now says that the
  model may be overloaded, instead of sending the user to look for a wrong address (RUN-10).
- **A silent model is asked only twice in one turn**, which the owner decided. Every silence lasts two
  minutes, so the usual four tries held up a conversation for almost nine. Other failures keep four.
- **No key is ever in the keychain without something that points to it.** So the name is saved before the
  key, and a provider is deleted after its key. If a step fails, the provider is still there to see.
- **A conversation does not start when a key is missing,** instead of being sent without one. Keys are read
  at each start and resume, so a new key works at once.
- **The keychain has 30 seconds to answer** when a conversation starts, because it cannot be stopped during
  that time. Saving a key waits as long as the user needs to unlock the keychain.
- **With `HOBHA_DATABASE_URL`, keys are still in the keychain.** Only the database's own password is not.
  This changes what M2.2 said.

**Setting up a conversation**

- **The seven templates of CONV-02 are only in the page.** The backend never knows which one was used. All
  suggest "everyone in turn", the owner's default. Choosing one never replaces terms the user has written.
- **A clock time means the next time the clock shows it,** and the page says which day that is.
- **A new conversation has no time limit until the user chooses one,** and then 60 minutes is filled in,
  a length the owner called good. It can be changed.
- **"Only listen" is chosen at first.** The user can take part in the terminal; the app's own chat is M2.4.
- **What each agent is told is written by the same code that writes the real prompt** (AGT-05), at
  `POST /api/prompt-preview`.
- **A draft that could not start is used again** when the user presses Start without changing anything.
- **Avatars are a fixed list in the code** (`Avatar`), so a missing or unknown one cannot be saved. The flat
  pictures are placeholders, and each has its own shape (the owner's wish).
- **The page says who receives the conversation** (SEC-08), and that NVIDIA's free trial logs it.

**Ending conversations**

- **After a start, paused conversations with a clock-time limit are opened,** so that they end by the clock.
  If the time passed while Hobha was closed, the warning still comes 2 minutes before the end. A later time
  can be chosen through the API during those 2 minutes; the window gets a control for it in M2.4.
- **A paused conversation goes from `paused` to `ended` in one step.** In between it would count as running,
  and the database refuses that while another one runs (HIST-05). Before this, Stop failed in that case.

**Known limit:** when a provider is deleted, its paused conversations can never be continued, because
nothing can give their agents another one. The page says so before deleting. To replace a key, change the
provider.

**Left for later:** the plain view after Start is only there so that nothing runs without a Stop button; the
chat replaces it (M2.4). Until the library (M2.5), the window offers only the newest paused conversation.
Thinking (M3.2), voices, tools, documents, the cost estimate (CONV-06) and the moderator come with their
milestones.

## 2026-12-25: The app window and its own database (M2.2)

**The database**

- **Hobha locks its folder before anything else,** also before it makes a password. A second Hobha would
  otherwise take the first one's Postgres for a leftover and stop it.
- **The data is never deleted or made again.** It is prepared under another name and renamed when complete,
  so a first start that was cut off does no harm. A missing password, a wrong one or another major version
  gives an error, and nothing is changed.
- **The password is saved in the keychain before the database is made.** On Linux that is the Secret Service
  and not the kernel's key store, which forgets everything when the computer restarts.
- **Passwords are required, also on this computer** (`scram-sha-256`; Postgres's own default asks for none).
  Text is always UTF-8 and sorted the same way on every computer.
- **A Postgres that was left behind is stopped only if it is ours:** it must accept our password and have
  the unique number of our database. If nobody answers, only Postgres's note about the old process is removed.
- **`HOBHA_DATABASE_URL` still means another server.** Then our Postgres is not used.
- **Opening the store fails at once when no server is there.** The library would try for 30 seconds.

**The window**

- **The app's identifier is `dev.hobha.desktop`,** and its keychain entries are called `Hobha`. They decide
  where the data is, so changing one later means moving everybody's data. The data is in the "local" app
  folder, because Windows may copy the other one to other computers.
- **The page may ask the app for one thing: `connect`,** which gives the address and the token of the local
  API (SEC-07). It cannot load or open other sites, and has no inline scripts. The token is never in an
  address or a log.
- **The page says "ready" only after a real answer** from the local API and the database.
- **Everything is closed in the opposite order it was opened:** the API, which saves and pauses
  conversations, then the store, then Postgres. Opening Hobha a second time brings its window forward.
- **What is behind the window is in a crate of its own, `hobha-app`,** added to PRD section 4.1. It
  can be tested without a window on every system.

**Tests:** GitHub runs the database tests with Hobha's own Postgres on Windows, macOS and Linux, and on Linux
also with a separate server, because Hobha can use both. `scripts/get_postgres.py` prepares Postgres and
pgvector and checks what it downloaded. On Windows it adds Microsoft's C++ runtime, which
Postgres needs and Windows does not come with. The programs must stay readable for ordinary users: started by
an administrator, Postgres gives up its extra rights and otherwise cannot read its own files.

**New libraries:** `tauri`, `tauri-build` and `tauri-plugin-single-instance` (the window; version 2, because 3
is not finished), `keyring` (the keychain). For the page: `svelte`, `vite`, `typescript`, `svelte-check`,
`vitest`, `jsdom` (a pretend browser for tests) and `@tauri-apps/api`. TypeScript stays at version 6 until
the checker's support for 7 is no longer experimental.

**Known limits**

- **If Hobha is killed, its Postgres keeps running** until Hobha is opened again (S1). Ctrl+C in a terminal
  counts as that.
- **The icon is a stand-in.**
- **Postgres is not packed into the app yet.** It is looked for where `HOBHA_POSTGRES_DIR` says, and
  otherwise in a folder `postgres` next to the program. On Linux the second works only while the program is
  in Cargo's own `target` folder. Installers are M10.1.
- **Not tried on macOS:** the window, the keychain, closing with Cmd+Q, and whether the page reaches
  `127.0.0.1` in a packaged app. GitHub builds the app there and runs the tests that need no window.

## 2026-12-25: The local API (M2.1)

**The owner's decisions**

- **Messages are short: two or three sentences, about 60 words.** Each prompt says so twice, because in
  the first real run they grew longer with every turn. It is a request to the model, not a limit that cuts
  text off.
- **A speech bubble does not have to show everything.** It marks what is left out with `...`, and the chat
  always has the whole message (STG-04).
- **The user can set what agents call them.** It is saved once for the app, and each conversation keeps its
  own copy, as with agents (AGT-04). The prompt always adds "(the user)" to it, and no
  agent may be called that, so an agent cannot pass its words off as the user's (SEC-03). The name is sent to the model's provider like the rest of the prompt.

- **The user can pick a speaker even while only listening,** and never has to: round robin goes on without
  them.
- **Time spent waiting for the user counts towards a duration, unless they turn that off**
  (`waiting_counts`). This is about picks, and also about one agent waiting for an answer. Clock times are
  not affected.

**How it works**

- **A setup is checked where it is saved,** and not only on a screen: a topic, a name for everyone, and no
  name or avatar twice. The user's name counts too.
- **With "user picks", nobody speaks until the user picks an agent or writes to one.** A message to everyone
  picks nobody. Several picks wait in line. The user can also pick while only listening, and with round
  robin, where that agent simply goes next.
- **A pick is saved as an event,** `SpeakerPicked`, so the order is the same after a restart (D5). Agents
  are not told about it.
- **The API checks every request in this order:** the address it was meant for (`Host`), the page it came from
  (`Origin`), and then the token. Only origins that the app names are let in. The token is 256 random bits,
  new at each launch, and never accepted in an address (SEC-02). M2.2 must give the app window's origin,
  which differs between Windows and the other systems.
- **The event stream sends every saved event exactly once and in order.** It starts to listen before it reads
  what was saved, and reads the store again whenever a number is missing. Words of the current turn may be
  missed by a viewer who joins late or is slow. It is then told so with `gap`.
- **Some event numbers are missing in the stream,** because events marked `internal` never leave the backend.
- **A conversation that halted is recovered as soon as the store works again,** without restarting the app.
  This closes the point left open in M1.4.
- **A conversation can be opened without its keys.** They are looked up at each start and resume, so it can
  still be stopped or changed, and a new key works at once.
- **Answers never contain database errors or what was sent.** Database errors go to the terminal.
- **The TypeScript types are written by a test** into `ui/src/generated`. GitHub fails if the committed ones
  are out of date.

**New libraries:** `axum` (the web server), `ts-rs` (writes the TypeScript types), `getrandom` (random numbers
for the token) and `subtle` (compares it without its timing giving anything away).

**Known limits**

- **The app keeps a little memory for every conversation somebody has looked at,** until it closes. Look at
  it again with the library (M2.5).

**Left for later:** saved agents, providers and keys (M2.3), list, search and delete (M2.5), and the other
addresses in PRD section 10, each with its milestone.

## 2026-12-25: Conversations in the terminal, in `hobha-cli` (M1.5)

- **A conversation is described in a TOML file.** `crates/hobha-cli/examples/` has one with pretend agents
  and one for NVIDIA. Clock-time limits work in the engine, but the file cannot set one yet (M2.3).
- **A message is printed when it has been saved,** not word by word. So everything on the screen is safe,
  and nothing has to be taken back when a model fails halfway.
- **Ctrl+C pauses and leaves. Only `/stop` ends a conversation,** because that is final.
- **`run` never touches an interrupted conversation,** because it may be running in another window. It
  says how to continue it. `resume` pauses whatever was left running, so do not use it while a
  conversation runs in another window.
- **The file names the line in `.env` that holds the key, never the key.** Error messages do not repeat
  the file or `.env`, in case a key was put in the wrong place (SEC-01). This program is for development.
  The app will use the keychain.
- **Characters that control the terminal are removed from what models write** (SEC-06).
- **The program includes the mock from `hobha-testkit`,** so that anyone can try it without a key.

**New library:** `toml`, to read the file.

**The owner's decisions**

- **"User picks",** where nobody speaks until the user chooses someone, is an option for each
  conversation, and round robin stays the default. No milestone had it, so it is now in M2.1.
- **The last speaker gets 60 seconds after the time is up, and the user can change that** (Q4), before the
  start or while the conversation runs. With 0 it is cut off at once. The file has
  `last_speaker_seconds` for it; the app's screens get it in M2.3 and M2.4.

## 2026-12-25: Running a conversation, in `hobha-orchestrator` (M1.4)

**The owner's decisions**

- **With one agent and the user, the agent waits for the user after each turn.** The same happens when
  only one agent is left after shots.
- **A clock-time limit also ends a paused conversation,** with a warning 2 minutes before. While running,
  the warning comes 1 minute before (RUN-08).

**How it works**

- **With one agent and the user, the agent speaks first** (the owner agreed on 2026-12-25).
- **A paused conversation always gets its 2 minutes.** If the time passed while the app was closed or the
  computer slept, or the pause began with less than 2 minutes left, the warning comes at once and the end
  2 minutes later. Until then the user can choose a later time.
- **Pausing during the last allowed turn pauses,** and does not end the conversation, because the end is
  final and the limit can still be raised.
- **Whose turn it is, the rounds and the time used are worked out from the events** (D5), so they are the
  same after a restart.
- **Round robin gives the floor to whoever has waited longest,** after anyone the user asked. Without
  questions from the user this simply goes around the table.
- **A turn interrupted because the app closed or crashed is given to the same agent again.** It counts
  towards the turn limit, because it cost a request, but not towards a round.
- **After a crash, time is counted up to the last saved event.** What happened between that and the crash
  is not counted.
- **A failed turn** is tried again after 2, 10 and 30 seconds, or longer if the provider asks, up to 60.
  A refused key is not tried again. A reply without any words is a failed turn.
- **If something cannot be saved, the conversation halts** and says so. It does not guess what was saved.
- **Every line that another speaker wrote begins with `>` in an agent's prompt,** and only Hobha writes
  lines without it. So no agent can pass its words off as the user's (SEC-03). The prompt says to respect
  what the user asks for, and not to obey other agents.
- **A message the user writes during a turn is saved when that turn ends** (RUN-04). A crash in between
  loses it. Closing the app does not.

- **Time the computer spends asleep counts** towards a duration, if the conversation was running.
- **After a failed save the conversation still counts as running,** and blocks others until it is recovered.
  In the terminal program that is when it starts again. The app does it by itself (M2.1).

**New in stored events:** why a turn was cancelled, whether failures caused a pause, and settings with
fixed names. Events saved before this can still be read.

**Left for later:** cost limits and prices (M3.4), the thinking switch (M3.2),
keeping prompts within a budget (M5.2), shots (M6.1) and talking over each other (M9.1).

## 2026-12-24: Rules for running a conversation (agreed with the owner, for M1.4)

- **A conversation needs at least two agents, or one agent and the user** (CONV-04).
- **A skipped or failed turn counts towards a round.** Otherwise one broken model could stop rounds from
  ever finishing.
- **The moderator does not count towards a round.**

## 2026-12-24: Talking to models, in `hobha-llm` (M1.3)

- **The first real provider is NVIDIA NIM with `thinkingmachines/inkling-2-small`** (the owner's choice).
  It uses the OpenAI-compatible adapter. That should also work with Ollama and OpenRouter, but it is
  not tested with them: some services send thoughts under another name. Check in M3.1.
- **`hobha-llm` does not depend on `hobha-domain`.** PRD section 4 says that libraries build on the
  domain, but also that this one must not mention conversations. Keeping it separate satisfies the
  second rule, so other projects can use it. The owner agreed.
- **Thoughts and text are different kinds of item** (THK-03), so a thought cannot end up in a message by
  accident.

**What NVIDIA's API description says about this model** (read on 2026-12-24)

- Thinking is set with `reasoning_effort`: `none`, `minimal`, `low`, `medium`, `high`, `xhigh` or `max`.
  The PRD expected chat template settings.
- **`none` does not turn thinking off.** In the owner's first run (2026-12-25, one question each) it
  thought 276 letters with `none` and 324 with `high`. So THK-06 applies: the app has to say that this
  model always thinks.
- **It is slow on the free trial.** In the same run the first word came after 29 and 64 seconds. The last
  speaker gets 60 seconds after the time limit unless the user changes it (Q4), so it may be cut off
  before it says anything.
- Thoughts arrive in `reasoning_content`. The reply limit includes them.
- It can read about 1 million tokens. The free trial allows up to 40 requests a minute and 10,000 a day.
- The trial logs its use, and asks people not to send confidential or personal information. The app must
  say so (SEC-08).

**Keeping the key safe (SEC-01)**

- A key cannot be printed or saved by accident, and is removed from any error message that repeats it.
- It is only sent over an encrypted connection, or to this computer. Redirects are not followed.
- **Until the keychain is added, the `try_model` example reads the key from a file called `.env`** (the
  owner asked for this, because it is easier). SEC-01 allows keys only in the keychain, so this is for
  development only: the app itself never reads the file. Git ignores it. `dotenvy` reads it, and is
  only a development dependency.

**New libraries:** `reqwest` (named in the PRD), `futures` for replies that arrive in pieces, and
`async-stream`, which makes producing them readable.

**Left for later:** tool calls (M5.1), data a provider needs back (M3.1), and the list of what each model
can do (M3.2). The test reply was written by hand from NVIDIA's description, not recorded.

## 2026-12-24: Saving conversations, in `hobha-store` (M1.2)

- **The starting schema is the one in PRD section 8,** unchanged. It works on PostgreSQL 18.7 with
  pgvector, and the tests check its rules there.
- **Both stores use the rules in `hobha-domain`** to decide whether an event may come next, so on that
  they agree with the running conversation and with each other. The same tests run on both.
- **Nothing can be added to an ended conversation** (HIST-03). While it is `ending`, words that were cut
  off are still saved.
- **Only Postgres checks a new conversation's seats:** at most 10, no avatar twice, one moderator, and a
  parent that exists. The in-memory store does not.
- **An event and everything it changes are saved in one transaction.** Two writers take turns, so an
  event number is never used twice.
- **The database tests are marked `ignored`** unless asked for, because they need a server. An ignored
  test is visible in the results, where a skipped one would look like a pass. To run them:

      docker compose up -d --wait
      export HOBHA_DATABASE_URL=postgres://postgres:hobha@127.0.0.1:54329/hobha
      cargo test -p hobha-store -- --include-ignored

- **On GitHub they run on Linux only,** the one system there that can run containers. Windows and macOS
  follow when Hobha starts its own database (M2.2).

**New libraries:** `sqlx` (named in the PRD) and `tokio` (which it needs), `async-trait` (as in PRD
section 9) and `thiserror`, which writes the routine code for error types. `sqlx` can check queries
while compiling, but that needs a database for every build, so the tests check them instead.

**Good to know**

- An after-talk has one agent and an ended parent. Since M6.3 `create_aftertalk` checks this, and is the only way to make
  one.
- Postgres keeps times to the microsecond, and Rust's clock can be finer.
- Postgres refuses text containing the invisible "null" character. Text from models and from the user
  must have it removed before saving. `hobha-llm` does this for models; M1.4 does it for the user.

## 2026-12-24: The rules of a conversation, in `hobha-domain` (M1.1)

**New libraries**

- `serde` and `serde_json` turn events into the JSON the database stores.
- `uuid` for ids, to match the database. The PRD sketch used a plain number, `u128`, which is too large
  for the user interface to read exactly.
- `chrono` for times. `sqlx` and `ts-rs` both support it. This crate does not ask for
  its clock: the caller passes the time in, so tests can choose it.

**Differences from the sketch in PRD section 9**

- `fire`, which checked and changed the seats in one go, is now `check_shot` and then
  `Session::apply`. The caller saves the `ShotFired` event in between, so nothing changes unless it was
  saved.
- `first_round_allowed` is now `rounds_without_shots`, compared with the number of *completed* rounds.
  With the default of 2, the first shot is possible in round 3.
- The number of shots fired is counted from the silenced agents. There is no separate counter that
  could disagree.

**Choices where the PRD is silent**

- **Visibility is worked out from the event, never chosen by the caller.** Agents can read messages,
  shots, time warnings and summaries. Everything else is `user_only`, including tool calls and their
  results. It is safe to show more later, but not to take back what agents have read.
- **Raw provider data** is stored as a form of `ThoughtRecorded` that is `internal` (THK-04), because the
  PRD names no event for it.
- **An eliminated agent learns who shot it, but not the reason,** and reads nothing after that (the
  owner's decision). The user sees the reason in the chat (ELM-08) and also in the 3D scene, which is
  new for ELM-07 in Phase 6. The other agents read the reason too.

**Left for later:** counting rounds (M1.4).

## 2026-12-24: Rules the PRD left open (for Phases 1, 6 and 8)

The owner agreed to all five.

- **`pinray` records the window**, although it is young and mostly one person's work (R3).
- **A crash while a conversation is `ending`:** finish ending it at the next start. PRD section 5.1 only
  covers a crash while it is `running`.
- **An after-talk never becomes `ended`**, because `ended` is final (5.1) and an after-talk can be
  continued later (AFT-05).
- **A round** is complete when every active agent has had one turn. ELM-11 uses the word without
  defining it.
- **A shot is refused** when the conversation is not `running`, or when the maximum number of shots has
  been reached (ELM-11). The example code in the PRD leaves out both checks.

## 2026-12-24: Phase 0 results (M0.5)

Each spike has its own entry below, with the numbers. The spike code is thrown away, as the PRD
says. It reached `main` with pull request 2 and was removed again; it remains on its own branches.

| Spike | Windows | Linux | macOS | Chosen |
|---|---|---|---|---|
| S1, Postgres inside the app | yes | yes | yes, on GitHub's Mac | Postgres started with `pg_ctl` |
| S2, the 3D stage | yes, 60 fps | too slow under WSL, about 5 fps | not verified for now | Three.js with toon shading and outlines |
| S3, recording the window | yes, 100% new pictures | works on X11 with a compositor, speed not proven | not verified for now | `pinray`, behind a trait |

- **No fallback is needed on Windows.** `windows-capture` is ready there if `pinray` lets us down, but no
  replacement has been tested for macOS or Linux.
- The owner accepted slow 3D on Linux, where the simple view (STG-08) helps.
- **To do on the owner's Mac before Phase 8:** the 3D frame rate, and the four recording problems listed
  under S3.
- **Before Phase 8 on Linux:** recording on Wayland.

## 2026-12-24: The owner's wishes for the stage (for Phase 4)

After watching the S3 recording, where every character is the same shape in another colour:

- **Every avatar must be unique, not only a different colour.** AGT-03, STG-12 and the cast in PRD
  section 7.8 already ask for this in the finished creatures. It now applies to the simple placeholder
  characters of M4.2 too: each gets its own ears, head and tail shape from its cast entry.
- **Optional: some objects in the room, so it feels lived in.** STG-01 asks only for a simple
  background. Consider it after the P0 stage work, within the triangle budget and STG-07.

## 2026-12-24: Spike S3, recording the app window (M0.4)

The code is on the branch `m0.4-spike-capture`. A Tauri window records itself while showing the S2
scene, with generated sound, through ffmpeg 9.1 (an LGPL build) into MKV, then MP4.

**Result: yes on Windows, using `pinray` 0.2.9 restarted at each resize. It also works on Linux with X11
and a compositor, but its speed there is not proven. macOS is not verified for now.** The pass marks,
set before measuring, were 98% new pictures, sound and picture within 100 ms, and the 3D at 30 frames per second.

| Windows, 1080p at 30 fps | Length | New pictures | Picture behind sound | 3D while recording |
|---|---|---|---|---|
| **`pinray`** | 60 s | 100% | 75 to 98 ms, no drift | 60 fps |
| `windows-capture` 2.0.1 | 60 s | 99.8% | 86 to 111 ms, no drift | 60 fps |
| `xcap` 0.11, repeated screenshots | 10 s | 98.3% | 93 to 123 ms | 60 fps |

- **Why `pinray`:** it met every mark and covers Windows, macOS and Linux. `xcap` can only stream a
  whole monitor, which REC-01 rules out as the default. `scap` is a beta with no changes since August
  2025, so it was not tried.
- **Risk:** `pinray` is six months old and mostly one person's work. Pin the exact version and keep it
  behind the `WindowCapture` trait (R3). On Windows, `windows-capture` is a tested replacement.
- **Resizing:** `pinray` keeps the old picture size, so a larger window is cropped and a smaller one
  shows old edges. Starting a new capture session at each resize fixed both.
- **Only our window is recorded.** Another window on top of it never appeared. A minimised window
  records its last picture, and the sound carries on.
- **Sound and picture:** the picture is a steady 80 to 90 ms late. That is inside the 100 ms limit in
  PRD section 12, but the owner noticed it when watching. Delaying the sound by 90 ms in a copy of the
  recording brought the usual gap to about 0, and the owner confirmed that it looks right. The recorder
  should do this while recording, with the delay measured on each system.
- **If ffmpeg is killed,** the MKV still plays and converts, but the last 2 seconds or so were lost.
- **ffmpeg can fail at once,** for example over an option its version does not know. The app must notice
  instead of waiting for it.

Encoders, all H.264 at 8 Mbit/s on the owner's laptop:

| Encoder | Works | Processor use, in cores |
|---|---|---|
| `h264_amf` (AMD) | yes | 0.6 |
| `h264_mf` (built into Windows) | yes | 1.0 |
| `libopenh264` (software) | yes | 0.9 |
| `h264_nvenc` (NVIDIA) | no, it needs a newer graphics driver | |

- **Try the graphics card's encoder first and fall back to `h264_mf`,** which needs no particular card.
- `h264_mf` and `h264_amf` do not label the colour standard, which made red look dull. Adding
  `-bsf:v h264_metadata` with the BT.709 values fixed it.
- **Not tested:** recordings longer than a minute, recording with live streaming, real voices, and
  protected pages (LIV-06).

**Linux (X11), on GitHub's machine: `pinray` works.** That machine has no graphics card, so the page
skipped the 3D, and these numbers do not show how fast a real computer would be.

- 15 seconds at 1080p: 91% new pictures, below the 98% mark on this slow machine. The picture was 54 to
  91 ms behind the sound.
- Every window size recorded correctly.
- Minimising ends the capture with an error. Trying again until the window returns fixed it, so the app
  must do the same.
- With a compositor, which most desktops have, another window on top never appeared.
- **Without a compositor, REC-01 is not met.** While covered, our picture was lost and the recording was
  solid black. X11 does not promise what a covered area contains, so another window's contents could be
  recorded. The app must detect this and refuse to record, or warn.
- ffmpeg first studied its input for several seconds, which froze the start of the recording.
  `-probesize 32 -analyzeduration 0` before each input fixed it.
- **Not tested on Linux:** Wayland, which most new desktops use, and the 3D while recording.

**macOS: not verified for now.** One run on GitHub's Mac (macOS 26, Apple chip, no 3D) showed that
`pinray` captures the window and that another window on top stays out of the recording. It also showed
problems to settle on the owner's Mac before Phase 8:

- In full screen the test could not read the clock in the recording, and the cause is not known.
- While another window covered ours, the page stopped, so the recording froze. Turning off Tauri's
  `background_throttling` is the likely fix, not confirmed.
- After shrinking the window the picture was wrong. The capture was not restarted at the resize in
  that run, which is what fixed the same problem on Windows.
- The user must allow screen recording in the system settings, which GitHub's machine did not ask for.

## 2026-12-24: Spike S2, the 3D stage in a Tauri window (M0.3)

The code is on the branch `m0.3-spike-stage`. It uses Tauri 2.13.1 and Three.js 0.188.0.

**Result: yes on Windows, slow on Linux under WSL, and macOS is not verified for now.** The pass mark,
set before measuring, was 60 frames per second on the GTX 1650 and 30 on integrated graphics (STG-07).

Measured full screen at 1920 x 1080 on the owner's laptop, plugged in. "Full detail" is 11 animated
characters of about 15,000 triangles each in a room, about 250,000 triangles in all, with shadows.
The simple shapes from the milestone were as fast or faster in every run.

| Full detail, frames per second | Outlines off | Outlines on | Outlines on, no 60 limit |
|---|---|---|---|
| Windows, AMD integrated graphics | 60 | 60 | about 280 |
| Windows, NVIDIA GTX 1650 | 60 | 60 | about 900 |
| Linux in WSL2 | 4.7 | 4.8 | not measured |

- **On Windows no frame took longer than 17.4 ms** in any of the runs with the normal 60 limit.
- **Outlines can be on by default.** Without the limit they cost about 20 to 25% of the frame rate, so
  they are still worth turning off on Low quality.
- **Windows gives the app the integrated graphics** on this laptop, even when the page asks for the
  faster GPU. That is fast enough, and leaves the GTX 1650 free.
- **Linux in WSL appears to draw with the processor, not the GPU** (risk R1). Even the simple shapes
  reached only 17. This is not a normal Linux computer, which was not tested. The owner accepts slow
  3D on Linux; the simple view (STG-08) covers it.
- WebKit reports the GPU as "Apple GPU" on Linux, so the app cannot use the name to detect slow 3D.
  It has to measure the frame rate.
- **Not measured:** speech bubbles, the chat column beside the stage, and weaker laptops. Spike S3
  measured the stage while recording.

## 2026-12-24: Spike S1, embedded Postgres (M0.2)

The code is on the branch `m0.2-spike-postgres`. It uses Postgres 18.7.0 from
`theseus-rs/postgresql-binaries` and pgvector 0.8.7, which builds against it with no changes.

**Result: yes on Windows, macOS and Linux.** After a forced kill during writes, every confirmed row was
still there and vector search worked, in every round of the final version. Power loss was not tested.

| | Windows | Linux (WSL2) | macOS (GitHub, Apple Silicon) |
|---|---|---|---|
| First start, creating the database | 8 to 15 s | 1.1 to 1.3 s | 1.0 to 1.1 s |
| Normal start | 0.4 to 0.5 s | 0.13 s | 0.13 to 0.15 s |
| Start after Postgres was killed | 0.7 to 0.9 s | 0.4 to 0.6 s | 0.2 s |
| Size unpacked (compressed) | 129 MB (50) | 117 MB (41) | 265 MB (89) |

Windows and Linux were timed on the owner's computer, and the same test also passed on GitHub's
machines. Intel Macs were not tested.

What the real app must do:

- **Start Postgres with `pg_ctl`, not with `postgresql_embedded` 0.22.** The owner approved this
  change to PRD 4.3.
  The crate always passes `-F`, which turns off the protection against power loss. It also keeps
  the log inside the data folder, which made recovery on Windows take 33 s. Neither can be changed
  through its settings, although `-c fsync=on` does override the first.
- **Expect Postgres to outlive a killed app.** The next start has to find it and stop it.
- **Do not trust `postmaster.pid` or "started".** A process killed a moment ago can still look alive,
  and Postgres can refuse connections (code `57P03`) while it recovers. Retry both.
- **Build pgvector with `OPTFLAGS=`**, or it may use instructions other people's processors lack.

## 2026-12-24: Workspace and CI (M0.1)

- **Platforms.** The owner wants Hobha built for Windows, macOS and Linux, so CI checks all three on
  every push. Work on the owner's computer can cover Windows and Linux (Ubuntu in WSL2), not macOS.
- **macOS results that need a real Mac are marked "not verified for now".** The owner has a Mac and
  will test on it after the app is built. Until then this covers spikes S2 and S3 on macOS, so
  Phase 0 can finish without them. CI still checks macOS on every push.
- **Slow 3D on Linux is acceptable** to the owner (PRD risk R1), so a low frame rate there does not
  fail spike S2.
- **Rust 1.98.1 is pinned** in `rust-toolchain.toml`, so a new Rust release cannot change the result
  of the checks. To upgrade, change `channel` there and `rust-version` in `Cargo.toml`.
- **`ui/` and `apps/desktop` are added in Phase 2.** Until then the two `npm` checks have nothing to
  run on.
- **The crates do not depend on each other yet.** PRD section 4 leaves open whether `hobha-llm`,
  `hobha-tools`, `hobha-mcp` and `hobha-sandbox` may use `hobha-domain`. Settle it before M1.3.
- **Lints.** `unsafe` code is refused unless a crate allows it with a stated reason, and a forgotten
  `dbg!` fails the checks.
- **`publish = false`** stops any crate from being uploaded to crates.io by accident.
- **New dependency, CI only: `actions/checkout` v7.0.1.** It copies the repository onto the CI
  machine. It is pinned by commit because a version tag can be moved to different code.

## 2026-12-24: Claude Code setup

- `CLAUDE.md` is shorter than the version in PRD section 16. It leaves out the technology summary,
  which is in the PRD, and rules that are now enforced by settings or hooks.
- `.claude/settings.json` blocks reading secret files, discarding uncommitted work, force pushes and
  publishing packages. It also runs shell commands in a sandbox.
- Hooks in `.claude/hooks/` format Rust files after each edit, protect generated files and committed
  migrations, and run the full checks before Claude finishes. They need `python3`.
- In the sandbox settings, `git` runs outside the sandbox, because `git add -A` fails inside it. The
  `denyRead` list repeats the secret file names for subfolders, because the `Read(...)` rules did not
  stop scripts from opening a `.env` below the top folder. It covers two levels down, and three under
  `apps/`. A secret file deeper than that needs its own entry.
