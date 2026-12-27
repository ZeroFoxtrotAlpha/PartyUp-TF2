untyped
// What a set of loadouts looks like as one line of text, shared by the menus (which write it), the match
// of whoever hosts (which reads it), and split screen (which shows it, sh_partyup_couch.nut).
//
// "1 <pilots> <values each> <titans> <values each> <pilot in use> <titan in use>" and then every
// value: pilot loadouts first, each in the order below. One space between two values.

global function PartyUp_PilotProps
global function PartyUp_TitanProps
global function PartyUp_LoadoutsHead
global function PartyUp_EscapeValue
global function PartyUp_UnescapeValue
global function PartyUp_Index

// The host's copy of a member's data has this set once their loadouts are in it. It's one of the
// game's own yes-or-no fields that nothing uses, and it's gone with the copy when they leave.
global const string PARTY_LOADOUTS_IN = "haveSeenCustomCoop"

global const int PARTY_LOADOUTS_HEAD = 7 // how many numbers come before the values

// In the order the server expects: a parent (weapon, titan) before its children (mods, skins), so a
// parent change doesn't reset what came before it.
array<string> function PartyUp_PilotProps()
{
	array<string> props = [
		"name", "suit", "race", "execution",
		"primary", "primaryAttachment", "primaryMod1", "primaryMod2", "primaryMod3",
		"secondary", "secondaryMod1", "secondaryMod2", "secondaryMod3",
		"weapon3", "weapon3Mod1", "weapon3Mod2", "weapon3Mod3",
		"ordnance", "passive1", "passive2",
		"skinIndex", "camoIndex",
		"primarySkinIndex", "primaryCamoIndex",
		"secondarySkinIndex", "secondaryCamoIndex",
		"weapon3SkinIndex", "weapon3CamoIndex"
	]
	return props
}

array<string> function PartyUp_TitanProps()
{
	array<string> props = [
		"name", "titanClass", "isPrime", "primaryMod", "special", "antirodeo",
		"passive1", "passive2", "passive3", "passive4", "passive5", "passive6",
		"skinIndex", "camoIndex", "decalIndex",
		"primarySkinIndex", "primaryCamoIndex",
		"primeSkinIndex", "primeCamoIndex", "primeDecalIndex",
		"titanExecution", "showArmBadge"
	]
	return props
}

// Both sides have to agree on this part, or the values would end up in the wrong places.
string function PartyUp_LoadoutsHead()
{
	return "1 " + NUM_PERSISTENT_PILOT_LOADOUTS + " " + PartyUp_PilotProps().len() + " " + NUM_PERSISTENT_TITAN_LOADOUTS + " " + PartyUp_TitanProps().len() + " "
}

// One value as one piece of a command: the game splits commands at spaces and at ( ) ' : { }, so
// those (and % and |) become %XX, and so does everything outside plain English letters.
string function PartyUp_EscapeValue( string value )
{
	string out = ""
	for ( int i = 0; i < value.len(); i++ )
	{
		var letter = value[ i ]
		int code = expect int( letter ) & 0xFF
		bool plain = ( code >= '0' && code <= '9' ) || ( code >= 'A' && code <= 'Z' ) || ( code >= 'a' && code <= 'z' ) || code == '_' || code == '-' || code == '.'
		out += plain ? value.slice( i, i + 1 ) : "%" + format( "%02X", code )
	}
	return out
}

string function PartyUp_UnescapeValue( string value )
{
	if ( value.find( "%" ) == null )
		return value
	string hex = "0123456789ABCDEF"
	string out = ""
	int i = 0
	while ( i < value.len() )
	{
		string c = value.slice( i, i + 1 )
		if ( c == "%" && i + 3 <= value.len() )
		{
			var hi = hex.find( value.slice( i + 1, i + 2 ).toupper() )
			var lo = hex.find( value.slice( i + 2, i + 3 ).toupper() )
			if ( hi != null && lo != null )
			{
				int code = expect int( hi ) * 16 + expect int( lo )
				if ( code >= 32 ) // nothing that ends a text or a line
					out += format( "%c", code )
				i += 3
				continue
			}
		}
		out += c
		i++
	}
	return out
}

// A small whole number, or -1 if it isn't one: tointeger() errors on bad input.
int function PartyUp_Index( string text )
{
	if ( text.len() == 0 || text.len() > 5 )
		return -1
	for ( int i = 0; i < text.len(); i++ )
	{
		var c = text[ i ]
		if ( c < '0' || c > '9' )
			return -1
	}
	return text.tointeger()
}
