# Translating PartyUp and the manager

PartyUp and the PartyUp Manager are in English only for now. Every text people see is in files of its own, though, so another language doesn't need changes all over the code.

| What | File | Kind |
| --- | --- | --- |
| PartyUp's pages, notices and key names | `package/mods/ZeroFoxtrotAlpha.PartyUp/mod/resource/partyup_english.txt` | Titanfall 2's own |
| Frontier Defense's questions in the lobby | `package/mods/ZeroFoxtrotAlpha.PartyUp.FrontierDefense/mod/resource/partyup_fd_english.txt` | Titanfall 2's own |
| Party notices from the Steam side ("Thunder joined the party.") | `plugin/texts/english.json` | JSON |
| The manager | `installer/texts/english.json` | JSON |

## The game's files

Copy the English file and give it the name of the language: `partyup_german.txt`, `partyup_french.txt`, `partyup_spanish.txt`, and so on, with the names Titanfall 2 uses. Change the second line to the same name, and translate the texts on the right. That's all: the game picks the file that goes with its own language, and whatever isn't translated yet stays English.

```
"lang"
{
	"Language" "german"
	"Tokens"
	{
		"PU_INVITE_FRIENDS" "Freunde einladen"
	}
}
```

- **Save it as UTF-16 LE with BOM.** The game can't read anything else. Git shows these files as normal text, because `.gitattributes` says what they are.
- **`%s1`, `%s2`** are filled in: a name, a number, a server. They can be in any order, but all of them have to be there.
- **`\n`** starts a new line, and **`\"`** is a quotation mark.
- **`%[Y_BUTTON|]%`** is the picture of a controller button, and **`` `1 ``**, **`` `2 ``** and **`^FFC83200`** change the color. Leave them as they are.

## The manager and the Steam side

These are JSON files, in groups. `{name}` and the like are filled in, in any order.

```json
{
  "home": {
    "back_to_game": "Back to Game"
  }
}
```

A new language is a new file next to `english.json`. The programs carry their texts inside them, so the first translation also needs a few lines in `installer/src/text.rs` and `plugin/src/text.rs`: which file goes with which language of Windows or Linux, and English for whatever is missing.

## Good to know

- **Room:** the pages are laid out for English. German is often a third longer, so look at the pages at 1280x800, and with Large Layout on.
- **Capitals:** buttons and headings are in Title Case, like the game's own. That's an English habit. Use what's normal in your language. The manager writes its headlines that way by itself, except for the words in `small_words_in_a_headline`. Put `*` there to turn that off.
- **Names stay:** PartyUp, Northstar, Titanfall 2, Steam, Discord, Spotify, and what the game itself calls things. Use the words Titanfall 2 uses in your language for modes, maps and Titans.
- **Quick chat** is sent in the language of whoever sends it.

## What stays English

- **What a server says in a match:** the messages of capture the flag and of Frontier Defense go to everyone in the match, also to players without PartyUp. They don't have these files, and would see the name of a text in place of the text.
- **Diagnostics, logs and bug reports**, so whoever helps can read them.
- **Chat commands** like `/p invite`.
- **The mods' names and descriptions** in Northstar's mod list, which doesn't translate them.

## Checking it

The manager and the plugin read their files in their own tests (`cargo test` in `installer/` and in `plugin/`). They say so if a text is missing, isn't used any more, or lost one of its places to fill in.