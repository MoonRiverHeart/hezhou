using System.Collections.Generic;
using System.Text.RegularExpressions;

namespace Hezhou
{
    // The bundled Mono runtime has no JSON framework. Read only direct scalar
    // fields of records in a named top-level array emitted by serde_json.
    // Nested dependencies and commands must never become buttons themselves.
    internal sealed class RegistryRow
    {
        private readonly Dictionary<string, string> fields = new Dictionary<string, string>();
        private static readonly Regex Tokens = new Regex(
            @"""(?:\\.|[^""\\])*""|[{}\[\]:,]|[^\s{}\[\]:,""]+");

        internal string Get(string key)
        {
            string value;
            return fields.TryGetValue(key, out value) ? value : "";
        }

        private static string Decode(string token)
        {
            if (token[0] != '"') return token == "null" ? "" : token;
            return Regex.Unescape(token.Substring(1, token.Length - 2));
        }

        internal static IEnumerable<RegistryRow> Read(string json, string key)
        {
            if (string.IsNullOrEmpty(json)) yield break;
            int depth = 0;
            string field = null;
            bool inArray = false;
            bool value = false;
            RegistryRow row = null;
            foreach (Match match in Tokens.Matches(json))
            {
                string token = match.Value;
                if (token == "{" || token == "[")
                {
                    if (depth == 1 && value && field == key && token == "[") inArray = true;
                    if (inArray && depth == 2 && token == "{") row = new RegistryRow();
                    depth++;
                    field = null;
                    value = false;
                }
                else if (token == "}" || token == "]")
                {
                    if (inArray && depth == 2) yield break;
                    if (depth == 3 && token == "}" && row != null)
                    {
                        yield return row;
                        row = null;
                    }
                    depth--;
                    field = null;
                    value = false;
                }
                else if (depth == 1 || (row != null && depth == 3))
                {
                    if (token == ",") { field = null; value = false; }
                    else if (token == ":") value = true;
                    else if (!value) field = Decode(token);
                    else if (row != null && field != null) row.fields[field] = Decode(token);
                }
            }
        }
    }
}
