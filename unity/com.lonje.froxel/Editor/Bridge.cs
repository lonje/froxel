// SPDX-License-Identifier: MIT
using System;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

namespace Froxel.Editor
{
    internal static class Bridge
    {
        const int Limit = 65536;
        static readonly UTF8Encoding Utf8 = new UTF8Encoding(false, true);

        internal static JObject Call(string sessionFile, string op, JObject values = null)
        {
            var session = JObject.Parse(File.ReadAllText(sessionFile));
            var root = (string)session["root"];
            if (session["v"]?.Type != JTokenType.Integer || (int)session["v"] != 1 ||
                (string)session["host"] != "127.0.0.1" ||
                session["port"]?.Type != JTokenType.Integer ||
                (int)session["port"] < 1 || (int)session["port"] > 65535 ||
                session["token"]?.Type != JTokenType.String || string.IsNullOrEmpty((string)session["token"]) ||
                string.IsNullOrEmpty(root) || !Path.IsPathRooted(root) ||
                Path.GetFullPath(root) != Path.GetDirectoryName(Path.GetFullPath(sessionFile)))
                throw new InvalidDataException("Choose the original Froxel session.json.");

            // Froxel uses the request ID as the file name across all clients.
            long requestId = BitConverter.ToInt64(Guid.NewGuid().ToByteArray(), 0) & ((1L << 52) - 1);
            var request = new JObject {
                ["v"] = 1, ["id"] = requestId, ["token"] = session["token"], ["op"] = op
            };
            if (values != null) request["values"] = values;
            var bytes = Utf8.GetBytes(request.ToString(Formatting.None) + "\n");
            if (bytes.Length > Limit + 1) throw new InvalidDataException("Parameters exceed 64 KiB.");

            using var client = new TcpClient { SendTimeout = 5000, ReceiveTimeout = 370000 };
            client.Connect(IPAddress.Loopback, (int)session["port"]);
            using var stream = client.GetStream();
            stream.Write(bytes, 0, bytes.Length);
            using var reader = new BufferedStream(stream);
            var buffer = new byte[Limit];
            int count = 0;
            while (true)
            {
                int b = reader.ReadByte();
                if (b < 0) throw new EndOfStreamException("Froxel disconnected.");
                if (b == 10) break;
                if (count == Limit) throw new InvalidDataException("Reply exceeds 64 KiB.");
                buffer[count++] = (byte)b;
            }
            var reply = JObject.Parse(Utf8.GetString(buffer, 0, count));
            var expected = op == "describe" ? "schema" : op == "status" ? "status" : "result";
            if ((string)reply["op"] == "error") throw new InvalidOperationException((string)reply["message"]);
            if ((int?)reply["v"] != 1 || (long?)reply["id"] != requestId || (string)reply["op"] != expected)
                throw new InvalidDataException("Unexpected Froxel reply.");
            if (expected == "result")
            {
                var path = Path.GetFullPath((string)reply["path"]);
                if (Path.GetDirectoryName(path) != Path.GetFullPath(root) || Path.GetExtension(path) != ".glb" ||
                    (File.GetAttributes(path) & FileAttributes.ReparsePoint) != 0)
                    throw new InvalidDataException("Invalid Froxel export path.");
                using var file = new BinaryReader(File.OpenRead(path));
                if (file.ReadUInt32() != 0x46546c67 || file.ReadUInt32() != 2 || file.ReadUInt32() != file.BaseStream.Length)
                    throw new InvalidDataException("Invalid glTF binary.");
                reply["path"] = path;
            }
            return reply;
        }
    }
}
