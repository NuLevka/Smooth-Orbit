package main

import (
	"crypto/tls"
	"crypto/x509"
	"encoding/json"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
)

func TestLocalSend(t *testing.T) {
	c, me, e := identity()
	if e != nil {
		t.Fatal(e)
	}
	f := filepath.Join(t.TempDir(), "Лев & test.txt")
	if e = os.WriteFile(f, []byte("hello"), 0600); e != nil {
		t.Fatal(e)
	}
	var uploads atomic.Int32
	server := httptest.NewUnstartedServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if len(r.TLS.PeerCertificates) != 1 || digest(r.TLS.PeerCertificates[0].Raw) != norm(me.Fingerprint) {
			t.Error("wrong client identity")
		}
		if r.Method != "POST" {
			t.Error("wrong verb")
		}
		switch r.URL.Path {
		case "/api/localsend/v2/prepare-upload":
			var j struct {
				Files map[string]struct {
					FileName string
					Size     int
				}
			}
			json.NewDecoder(r.Body).Decode(&j)
			if j.Files["1"].FileName != filepath.Base(f) || j.Files["1"].Size != 5 {
				t.Error("metadata")
			}
			io.WriteString(w, "{\"sessionId\":\"abc\",\"files\":{\"1\":\"token+1\"}}")
		case "/api/localsend/v2/upload":
			b, _ := io.ReadAll(r.Body)
			q := r.URL.Query()
			if q.Get("fileId") != "1" || q.Get("token") != "token+1" || q.Get("sessionId") != "abc" || string(b) != "hello" {
				t.Error("payload")
			}
			uploads.Add(1)
		default:
			t.Error("path")
		}
	}))
	// Advertise an unrelated issuer while requiring a self-signed client identity.
	pool := x509.NewCertPool()
	pool.AddCert(&x509.Certificate{RawSubject: []byte{0x30, 0x00}})
	server.TLS = &tls.Config{ClientAuth: tls.RequireAnyClientCert, ClientCAs: pool}
	server.StartTLS()
	defer server.Close()
	p := Peer{IP: "127.0.0.1", Port: server.Listener.Addr().(*net.TCPAddr).Port, Fingerprint: digest(server.Certificate().Raw)}
	if e = upload(c, me, p, []string{f}); e != nil {
		t.Fatal(e)
	}
	p.Fingerprint = strings.Repeat("0", 64)
	if upload(c, me, p, []string{f}) == nil || uploads.Load() != 1 {
		t.Error("fingerprint mismatch not rejected")
	}
}

func TestReceiveConsentAndCollision(t *testing.T) {
	dir := t.TempDir()
	rv := &receiver{dir: dir}
	answer := false
	rv.emit = func(event any) {
		e := event.(map[string]any)
		if e["event"] == "incoming" {
			rv.decide(e["sessionId"].(string), answer)
		}
	}
	h := rv.handler()
	post := func(path, body string) *httptest.ResponseRecorder {
		w := httptest.NewRecorder()
		h.ServeHTTP(w, httptest.NewRequest("POST", "/api/localsend/v2/"+path, strings.NewReader(body)))
		return w
	}
	req := `{"info":{"alias":"Test"},"files":{"1":{"id":"1","fileName":"photo.txt","size":3}}}`
	if w := post("prepare-upload", req); w.Code == 200 {
		t.Fatal("decline was ignored")
	}
	if files, _ := os.ReadDir(dir); len(files) != 0 {
		t.Fatal("files created before consent")
	}
	answer = true
	var reply struct {
		SessionId string
		Files     map[string]string
	}
	w := post("prepare-upload", req)
	if w.Code != 200 || json.Unmarshal(w.Body.Bytes(), &reply) != nil {
		t.Fatal(w.Code)
	}
	url := "upload?sessionId=" + reply.SessionId + "&fileId=1&token="
	if post(url+"wrong", "abc").Code != 403 {
		t.Fatal("bad token accepted")
	}
	url += reply.Files["1"]
	if post(url, "long").Code == 200 {
		t.Fatal("length mismatch accepted")
	}
	if err := os.WriteFile(filepath.Join(dir, "photo.txt"), []byte("old"), 0600); err != nil {
		t.Fatal(err)
	}
	if w := post(url, "abc"); w.Code != 200 {
		t.Fatal(w.Code)
	}
	for file, want := range map[string]string{"photo.txt": "old", "photo (1).txt": "abc"} {
		got, err := os.ReadFile(filepath.Join(dir, file))
		if err != nil || string(got) != want {
			t.Fatal(file, err)
		}
	}
	if files, _ := os.ReadDir(dir); len(files) != 2 {
		t.Fatal("temporary files remain")
	}
}
