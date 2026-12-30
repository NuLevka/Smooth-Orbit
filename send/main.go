package main

import (
	"bufio"
	"bytes"
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"crypto/tls"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/hex"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"math/big"
	"mime"
	"net"
	"net/http"
	"net/url"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

type Peer struct {
	Alias        string `json:"alias"`
	IP           string `json:"ip,omitempty"`
	Port         int    `json:"port"`
	Protocol     string `json:"protocol"`
	Version      string `json:"version"`
	DeviceModel  string `json:"deviceModel,omitempty"`
	Fingerprint  string `json:"fingerprint"`
	Kind         string `json:"deviceType"`
	Announce     bool   `json:"announce"`
	Announcement bool   `json:"announcement"`
}

type IncomingFileMeta struct {
	ID       string `json:"id"`
	FileName string `json:"fileName"`
	Size     int64  `json:"size"`
	FileType string `json:"fileType"`
	SHA256   string `json:"sha256,omitempty"`
}

type IncomingFileSummary struct {
	ID   string `json:"id"`
	Name string `json:"name"`
	Size int64  `json:"size"`
}

type recvSession struct {
	id         string
	sender     string
	senderKind string
	tokens     map[string]string
	meta       map[string]IncomingFileMeta
	done       map[string]bool
	parts      map[string]string
	received   []string
	total      int
	decision   chan bool
	decided    bool
	canceled   bool
}

type receiver struct {
	mu         sync.Mutex
	cert       tls.Certificate
	me         Peer
	dir        string
	autoAccept atomic.Bool
	emit       func(any)
	active     *recvSession
}

func digest(raw []byte) string { h := sha256.Sum256(raw); return hex.EncodeToString(h[:]) }

func defaultAlias() string {
	h, err := os.Hostname()
	if err == nil {
		h = strings.TrimSpace(h)
		if h != "" {
			r := []rune(h)
			if len(r) > 48 {
				h = string(r[:48])
			}
			return h
		}
	}
	return "Smooth Orbit"
}

func identityWithAlias(alias string) (tls.Certificate, Peer, error) {
	var c tls.Certificate
	var p Peer
	alias = strings.TrimSpace(alias)
	if alias == "" {
		alias = defaultAlias()
	}
	key, e := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if e != nil {
		return c, p, e
	}
	now := time.Now()
	tmpl := &x509.Certificate{
		Subject:      pkix.Name{CommonName: alias},
		SerialNumber: big.NewInt(now.UnixNano()),
		NotBefore:    now.Add(-time.Hour),
		NotAfter:     now.Add(365 * 24 * time.Hour),
		KeyUsage:     x509.KeyUsageDigitalSignature,
		ExtKeyUsage:  []x509.ExtKeyUsage{x509.ExtKeyUsageServerAuth, x509.ExtKeyUsageClientAuth},
	}
	raw, e := x509.CreateCertificate(rand.Reader, tmpl, tmpl, &key.PublicKey, key)
	if e != nil {
		return c, p, e
	}
	c = tls.Certificate{Certificate: [][]byte{raw}, PrivateKey: key}
	p = Peer{
		Alias:       alias,
		Version:     "2.0",
		DeviceModel: "Windows",
		Kind:        "desktop",
		Protocol:    "https",
		Fingerprint: strings.ToUpper(digest(raw)),
		Port:        53317,
	}
	return c, p, nil
}

func identity() (tls.Certificate, Peer, error) {
	return identityWithAlias("Smooth Orbit")
}

func norm(s string) string { return strings.ToLower(strings.ReplaceAll(s, ":", "")) }

func valid(p Peer) bool {
	ip := net.ParseIP(p.IP)
	b, e := hex.DecodeString(norm(p.Fingerprint))
	return e == nil && len(b) == 32 && ip.To4() != nil && (ip.IsPrivate() || ip.IsLinkLocalUnicast()) && p.Port > 0 && p.Port <= 65535 && p.Protocol == "https" && p.Alias != "" && len(p.Alias) < 160
}

func localPrivateIPs() map[string]bool {
	ips := map[string]bool{}
	addrs, _ := net.InterfaceAddrs()
	for _, a := range addrs {
		if n, ok := a.(*net.IPNet); ok && n.IP.To4() != nil && (n.IP.IsPrivate() || n.IP.IsLinkLocalUnicast()) {
			ips[n.IP.String()] = true
		}
	}
	return ips
}

func primaryIPv4() string {
	ifaces, _ := net.Interfaces()
	fallback := ""
	for _, iface := range ifaces {
		if iface.Flags&net.FlagUp == 0 || iface.Flags&net.FlagLoopback != 0 {
			continue
		}
		nameLow := strings.ToLower(iface.Name)
		isVirtual := strings.Contains(nameLow, "vethernet") ||
			strings.Contains(nameLow, "virtual") ||
			strings.Contains(nameLow, "vmware") ||
			strings.Contains(nameLow, "docker") ||
			strings.Contains(nameLow, "loopback") ||
			strings.Contains(nameLow, "hyper-v") ||
			strings.Contains(nameLow, "wsl")
		addrs, err := iface.Addrs()
		if err != nil {
			continue
		}
		for _, a := range addrs {
			n, ok := a.(*net.IPNet)
			if !ok || n.IP.To4() == nil {
				continue
			}
			ip := n.IP.To4()
			if ip.IsPrivate() {
				if !isVirtual {
					return ip.String()
				}
				if fallback == "" {
					fallback = ip.String()
				}
			} else if ip.IsLinkLocalUnicast() && fallback == "" {
				fallback = ip.String()
			}
		}
	}
	return fallback
}

func scan(c tls.Certificate, me Peer) ([]Peer, error) {
	ips := localPrivateIPs()
	peers := map[string]Peer{}
	var mu sync.Mutex
	if len(ips) == 0 {
		return nil, errors.New("Нет подключения к локальной сети")
	}
	add := func(p Peer, ip string) {
		p.IP = ip
		if !valid(p) || ips[ip] || p.Fingerprint == me.Fingerprint {
			return
		}
		mu.Lock()
		defer mu.Unlock()
		if len(peers) < 32 {
			peers[norm(p.Fingerprint)] = p
		}
	}
	ln, e := net.Listen("tcp4", ":0")
	if e != nil {
		return nil, e
	}
	defer ln.Close()
	me.Port = ln.Addr().(*net.TCPAddr).Port
	srv := http.Server{
		ReadTimeout:    2 * time.Second,
		WriteTimeout:   2 * time.Second,
		MaxHeaderBytes: 8192,
		TLSConfig:      &tls.Config{Certificates: []tls.Certificate{c}, MinVersion: tls.VersionTLS12, ClientAuth: tls.RequestClientCert},
		Handler: http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			if r.URL.Path != "/api/localsend/v2/register" || r.Method != "POST" {
				http.NotFound(w, r)
				return
			}
			var p Peer
			if json.NewDecoder(io.LimitReader(r.Body, 8192)).Decode(&p) != nil {
				w.WriteHeader(400)
				return
			}
			ip, _, _ := net.SplitHostPort(r.RemoteAddr)
			if r.TLS != nil && len(r.TLS.PeerCertificates) > 0 {
				p.Fingerprint = digest(r.TLS.PeerCertificates[0].Raw)
			}
			add(p, ip)
			w.Header().Set("Content-Type", "application/json")
			json.NewEncoder(w).Encode(me)
		}),
	}
	go srv.ServeTLS(ln, "", "")
	defer srv.Close()
	dest := &net.UDPAddr{IP: net.IPv4(224, 0, 0, 167), Port: 53317}
	ifaces, _ := net.Interfaces()
	for i := range ifaces {
		if ifaces[i].Flags&net.FlagUp == 0 || ifaces[i].Flags&net.FlagMulticast == 0 {
			continue
		}
		sock, err := net.ListenMulticastUDP("udp4", &ifaces[i], dest)
		if err != nil {
			continue
		}
		defer sock.Close()
		go func() {
			buf := make([]byte, 8192)
			for {
				n, src, err := sock.ReadFromUDP(buf)
				if err != nil {
					return
				}
				var p Peer
				if json.Unmarshal(buf[:n], &p) == nil {
					add(p, src.IP.String())
				}
			}
		}()
	}
	ann := me
	ann.Announce = true
	ann.Announcement = true
	b, _ := json.Marshal(ann)
	sent := false
	for ip := range ips {
		sock, err := net.DialUDP("udp4", &net.UDPAddr{IP: net.ParseIP(ip)}, dest)
		if err == nil {
			_, err = sock.Write(b)
			if err == nil {
				sent = true
			}
			sock.Close()
		}
	}
	if !sent {
		return nil, errors.New("Не удалось запустить поиск")
	}
	time.Sleep(2600 * time.Millisecond)
	mu.Lock()
	defer mu.Unlock()
	out := []Peer{}
	for _, p := range peers {
		out = append(out, p)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Alias < out[j].Alias })
	return out, nil
}

func send(c tls.Certificate, me, peer Peer, files []string) error {
	if !valid(peer) || len(files) == 0 {
		return errors.New("Устройство недоступно")
	}
	return upload(c, me, peer, files)
}

var errMismatch = errors.New("Сертификат изменился. Повтори поиск")

func explain(err error) error {
	if errors.Is(err, errMismatch) {
		return errMismatch
	}
	var ne net.Error
	var op *net.OpError
	if errors.As(err, &op) && op.Op == "dial" {
		if op.Timeout() {
			return errors.New("Нет ответа. Открой приёмник на телефоне")
		}
		return errors.New("Устройство недоступно. Повтори поиск")
	}
	if strings.Contains(err.Error(), "awaiting response headers") {
		return errors.New("Время ожидания подтверждения истекло")
	}
	if errors.As(err, &ne) && ne.Timeout() {
		return errors.New("Истекло время подключения к устройству")
	}
	var ue *url.Error
	if errors.As(err, &ue) {
		err = ue.Err
	}
	return fmt.Errorf("Передача файлов · %v", err)
}

func upload(c tls.Certificate, me, peer Peer, files []string) error {
	tc := &tls.Config{
		GetClientCertificate: func(*tls.CertificateRequestInfo) (*tls.Certificate, error) { return &c, nil },
		MinVersion:           tls.VersionTLS12,
		InsecureSkipVerify:   true,
		VerifyConnection: func(s tls.ConnectionState) error {
			if len(s.PeerCertificates) == 0 || digest(s.PeerCertificates[0].Raw) != norm(peer.Fingerprint) {
				return errMismatch
			}
			return nil
		},
	}
	client := &http.Client{
		Transport:     &http.Transport{TLSClientConfig: tc, DialContext: (&net.Dialer{Timeout: 6 * time.Second}).DialContext, TLSHandshakeTimeout: 6 * time.Second, ResponseHeaderTimeout: 100 * time.Second},
		CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse },
	}
	defer client.CloseIdleConnections()
	base := fmt.Sprintf("https://%s:%d/api/localsend/v2/", peer.IP, peer.Port)
	meta := map[string]any{}
	sizes := map[string]int64{}
	names := map[string]bool{}
	for i, path := range files {
		st, e := os.Stat(path)
		if e != nil || !st.Mode().IsRegular() {
			return errors.New("Выберите файлы без папок")
		}
		id := fmt.Sprint(i + 1)
		name := filepath.Base(path)
		if names[strings.ToLower(name)] {
			return errors.New("Есть файлы с одинаковым именем")
		}
		names[strings.ToLower(name)] = true
		typ := mime.TypeByExtension(filepath.Ext(path))
		if typ == "" {
			typ = "application/octet-stream"
		}
		sizes[id] = st.Size()
		meta[id] = map[string]any{"id": id, "fileName": name, "size": st.Size(), "fileType": typ}
	}
	body, _ := json.Marshal(map[string]any{"info": me, "files": meta})
	var resp *http.Response
	var e error
	for attempt := 0; attempt < 2; attempt++ {
		resp, e = client.Post(base+"prepare-upload", "application/json", bytes.NewReader(body))
		var op *net.OpError
		if e == nil || !errors.As(e, &op) || op.Op != "dial" || attempt == 1 {
			break
		}
		time.Sleep(500 * time.Millisecond)
	}
	if e != nil {
		return explain(e)
	}
	defer resp.Body.Close()
	if resp.StatusCode == 401 {
		return errors.New("Нужен PIN-код на принимающем устройстве")
	}
	if resp.StatusCode == 403 {
		return errors.New("Получатель отклонил запрос")
	}
	if resp.StatusCode != 200 {
		return fmt.Errorf("Передача файлов · HTTP %d", resp.StatusCode)
	}
	var reply struct {
		SessionId string
		Files     map[string]string
	}
	if json.NewDecoder(io.LimitReader(resp.Body, 1<<20)).Decode(&reply) != nil || reply.SessionId == "" {
		return errors.New("Некорректный ответ")
	}
	done := 0
	for i, path := range files {
		id := fmt.Sprint(i + 1)
		token := reply.Files[id]
		if token == "" {
			continue
		}
		params := url.Values{"sessionId": {reply.SessionId}, "fileId": {id}, "token": {token}}
		f, e := os.Open(path)
		if e != nil {
			return e
		}
		ctx, cancel := context.WithTimeout(context.Background(), time.Hour)
		req, e := http.NewRequestWithContext(ctx, "POST", base+"upload?"+params.Encode(), f)
		if e != nil {
			f.Close()
			cancel()
			return e
		}
		req.ContentLength = sizes[id]
		req.Header.Set("Content-Type", "application/octet-stream")
		if sizes[id] == 0 {
			req.Body = http.NoBody
		}
		res, e := client.Do(req)
		f.Close()
		if e == nil {
			res.Body.Close()
		}
		cancel()
		if e != nil || res.StatusCode < 200 || res.StatusCode >= 300 {
			return fmt.Errorf("Передано %d из %d · ошибка связи", done, len(files))
		}
		done++
	}
	if done != len(files) {
		return fmt.Errorf("Принято %d из %d", done, len(files))
	}
	return nil
}

func randomHex(n int) string {
	b := make([]byte, n)
	_, _ = rand.Read(b)
	return hex.EncodeToString(b)
}

func isReservedWindowsName(stem string) bool {
	u := strings.ToUpper(strings.TrimSpace(stem))
	switch u {
	case "CON", "PRN", "AUX", "NUL",
		"COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
		"LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9":
		return true
	}
	return false
}

func sanitizeFileName(name string) string {
	name = strings.ReplaceAll(name, "\\", "/")
	name = strings.TrimSpace(name)
	name = path.Base(name)
	if name == "" || name == "." || name == "/" || name == ".." {
		return "file"
	}
	var b strings.Builder
	b.Grow(len(name))
	for _, r := range name {
		if r < 0x20 || r == 0x7f {
			continue
		}
		switch r {
		case '<', '>', ':', '"', '/', '\\', '|', '?', '*':
			b.WriteRune('_')
		default:
			b.WriteRune(r)
		}
	}
	out := strings.TrimRight(strings.TrimSpace(b.String()), ". ")
	if out == "" || out == "." || out == ".." {
		return "file"
	}
	// Limit length while preserving extension.
	ext := path.Ext(out)
	stem := strings.TrimSuffix(out, ext)
	if stem == "" {
		stem = "file"
	}
	if isReservedWindowsName(stem) {
		stem = "_" + stem
	}
	sr := []rune(stem)
	if len(sr) > 160 {
		stem = string(sr[:160])
	}
	er := []rune(ext)
	if len(er) > 24 {
		ext = string(er[:24])
	}
	return stem + ext
}

func uniquePath(dir, safeName string) string {
	candidate := filepath.Join(dir, safeName)
	if _, err := os.Stat(candidate); errors.Is(err, os.ErrNotExist) {
		return candidate
	}
	ext := filepath.Ext(safeName)
	stem := strings.TrimSuffix(safeName, ext)
	for i := 1; i < 10000; i++ {
		next := filepath.Join(dir, fmt.Sprintf("%s (%d)%s", stem, i, ext))
		if _, err := os.Stat(next); errors.Is(err, os.ErrNotExist) {
			return next
		}
	}
	return filepath.Join(dir, fmt.Sprintf("%s-%s%s", stem, randomHex(4), ext))
}

func (rv *receiver) infoReply() Peer {
	p := rv.me
	p.Announce = false
	p.Announcement = false
	return p
}

func (rv *receiver) decide(sessionID string, accept bool) {
	rv.mu.Lock()
	s := rv.active
	if s == nil || (sessionID != "" && s.id != sessionID) || s.decided {
		rv.mu.Unlock()
		return
	}
	s.decided = true
	ch := s.decision
	rv.mu.Unlock()
	select {
	case ch <- accept:
	default:
	}
}

func (rv *receiver) cleanupActive() {
	rv.mu.Lock()
	s := rv.active
	rv.active = nil
	if s != nil {
		s.canceled = true
		if !s.decided {
			s.decided = true
			select {
			case s.decision <- false:
			default:
			}
		}
		for _, part := range s.parts {
			_ = os.Remove(part)
		}
	}
	rv.mu.Unlock()
}

func (rv *receiver) handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("/api/localsend/v2/info", func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet {
			w.WriteHeader(http.StatusMethodNotAllowed)
			return
		}
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(rv.infoReply())
	})
	mux.HandleFunc("/api/localsend/v2/register", func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost {
			w.WriteHeader(http.StatusMethodNotAllowed)
			return
		}
		_, _ = io.Copy(io.Discard, io.LimitReader(r.Body, 16384))
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(rv.infoReply())
	})
	mux.HandleFunc("/api/localsend/v2/prepare-upload", func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost {
			w.WriteHeader(http.StatusMethodNotAllowed)
			return
		}
		var req struct {
			Info  Peer                        `json:"info"`
			Files map[string]IncomingFileMeta `json:"files"`
		}
		if err := json.NewDecoder(io.LimitReader(r.Body, 512*1024)).Decode(&req); err != nil {
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		if len(req.Files) == 0 || len(req.Files) > 500 {
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		sender := strings.TrimSpace(req.Info.Alias)
		if sender == "" {
			sender = "Устройство"
		}
		senderKind := req.Info.Kind
		if senderKind == "" {
			senderKind = "mobile"
		}
		var summaries []IncomingFileSummary
		var totalSize int64
		for id, f := range req.Files {
			if id == "" || f.Size < 0 || f.Size > 1<<50 {
				w.WriteHeader(http.StatusBadRequest)
				return
			}
			if f.ID == "" {
				f.ID = id
				req.Files[id] = f
			}
			summaries = append(summaries, IncomingFileSummary{
				ID:   id,
				Name: sanitizeFileName(f.FileName),
				Size: f.Size,
			})
			if f.Size > 0 {
				totalSize += f.Size
			}
		}
		sort.Slice(summaries, func(i, j int) bool { return summaries[i].Name < summaries[j].Name })

		sid := randomHex(16)
		s := &recvSession{
			id:         sid,
			sender:     sender,
			senderKind: senderKind,
			tokens:     map[string]string{},
			meta:       req.Files,
			done:       map[string]bool{},
			parts:      map[string]string{},
			total:      len(req.Files),
			decision:   make(chan bool, 1),
		}
		rv.mu.Lock()
		if rv.active != nil {
			rv.mu.Unlock()
			w.WriteHeader(http.StatusConflict)
			return
		}
		rv.active = s
		rv.mu.Unlock()

		accepted := rv.autoAccept.Load()
		if accepted {
			rv.mu.Lock()
			s.decided = true
			rv.mu.Unlock()
		} else {
			rv.emit(map[string]any{
				"event":      "incoming",
				"sessionId":  sid,
				"sender":     sender,
				"senderKind": senderKind,
				"files":      summaries,
				"totalSize":  totalSize,
			})
			timer := time.NewTimer(60 * time.Second)
			defer timer.Stop()
			select {
			case ok := <-s.decision:
				accepted = ok
			case <-timer.C:
				rv.mu.Lock()
				if rv.active == s {
					rv.active = nil
				}
				rv.mu.Unlock()
				rv.emit(map[string]any{"event": "expired", "sessionId": sid})
				w.WriteHeader(http.StatusForbidden)
				return
			case <-r.Context().Done():
				rv.mu.Lock()
				if rv.active == s {
					rv.active = nil
				}
				rv.mu.Unlock()
				rv.emit(map[string]any{"event": "canceled", "sessionId": sid})
				return
			}
		}

		if !accepted {
			rv.mu.Lock()
			if rv.active == s {
				rv.active = nil
			}
			rv.mu.Unlock()
			rv.emit(map[string]any{"event": "declined", "sessionId": sid})
			w.WriteHeader(http.StatusForbidden)
			return
		}

		rv.mu.Lock()
		if s.canceled || rv.active != s {
			rv.mu.Unlock()
			w.WriteHeader(http.StatusForbidden)
			return
		}
		for id := range req.Files {
			s.tokens[id] = randomHex(16)
		}
		tokensCopy := make(map[string]string, len(s.tokens))
		for k, v := range s.tokens {
			tokensCopy[k] = v
		}
		rv.mu.Unlock()

		rv.emit(map[string]any{
			"event":     "receiving",
			"sessionId": sid,
			"sender":    sender,
			"count":     len(req.Files),
			"totalSize": totalSize,
		})
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(map[string]any{
			"sessionId": sid,
			"files":     tokensCopy,
		})
	})
	mux.HandleFunc("/api/localsend/v2/upload", func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost {
			w.WriteHeader(http.StatusMethodNotAllowed)
			return
		}
		q := r.URL.Query()
		sid := q.Get("sessionId")
		fileID := q.Get("fileId")
		token := q.Get("token")

		rv.mu.Lock()
		s := rv.active
		if s == nil || s.id != sid || s.canceled {
			rv.mu.Unlock()
			w.WriteHeader(http.StatusForbidden)
			return
		}
		expected := s.tokens[fileID]
		meta, ok := s.meta[fileID]
		if !ok || expected == "" || subtle.ConstantTimeCompare([]byte(expected), []byte(token)) != 1 {
			rv.mu.Unlock()
			w.WriteHeader(http.StatusForbidden)
			return
		}
		if s.done[fileID] {
			rv.mu.Unlock()
			w.WriteHeader(http.StatusOK)
			return
		}
		safeName := sanitizeFileName(meta.FileName)
		if err := os.MkdirAll(rv.dir, 0755); err != nil {
			rv.mu.Unlock()
			w.WriteHeader(http.StatusInternalServerError)
			return
		}
		dest := uniquePath(rv.dir, safeName)
		if _, busy := s.parts[fileID]; busy {
			rv.mu.Unlock()
			w.WriteHeader(http.StatusConflict)
			return
		}
		f, err := os.CreateTemp(rv.dir, ".smooth-*.part")
		if err != nil {
			rv.mu.Unlock()
			w.WriteHeader(http.StatusInternalServerError)
			return
		}
		part := f.Name()
		defer os.Remove(part)
		s.parts[fileID] = part
		rv.mu.Unlock()

		written, copyErr := io.Copy(f, io.LimitReader(r.Body, meta.Size+1))
		closeErr := f.Close()
		if written != meta.Size || copyErr != nil || closeErr != nil {
			_ = os.Remove(part)
			rv.mu.Lock()
			if s.parts[fileID] == part {
				delete(s.parts, fileID)
			}
			rv.mu.Unlock()
			w.WriteHeader(http.StatusInternalServerError)
			return
		}
		rv.mu.Lock()
		defer rv.mu.Unlock()
		if rv.active != s || s.canceled {
			w.WriteHeader(http.StatusConflict)
			return
		}
		if err := os.Link(part, dest); err != nil {
			// Destination might have been created concurrently; try another unique name.
			alt := uniquePath(rv.dir, safeName)
			if err2 := os.Link(part, alt); err2 != nil {
				_ = os.Remove(part)
				w.WriteHeader(http.StatusInternalServerError)
				return
			}
			dest = alt
		}

		delete(s.parts, fileID)
		s.done[fileID] = true
		s.received = append(s.received, dest)
		doneCount := len(s.done)
		totalCount := s.total
		allDone := doneCount >= totalCount
		var receivedCopy []string
		sender := s.sender
		if allDone {
			receivedCopy = append([]string(nil), s.received...)
			if rv.active == s {
				rv.active = nil
			}
		}

		rv.emit(map[string]any{
			"event":     "progress",
			"sessionId": sid,
			"done":      doneCount,
			"total":     totalCount,
			"file":      dest,
		})
		if allDone {
			rv.emit(map[string]any{
				"event":     "received",
				"sessionId": sid,
				"sender":    sender,
				"files":     receivedCopy,
			})
		}
		w.WriteHeader(http.StatusOK)
	})
	mux.HandleFunc("/api/localsend/v2/cancel", func(w http.ResponseWriter, r *http.Request) {
		sid := r.URL.Query().Get("sessionId")
		rv.mu.Lock()
		s := rv.active
		matched := s != nil && (sid == "" || s.id == sid)
		if matched {
			rv.active = nil
			s.canceled = true
			if !s.decided {
				s.decided = true
				select {
				case s.decision <- false:
				default:
				}
			}
			for _, part := range s.parts {
				_ = os.Remove(part)
			}
		}
		rv.mu.Unlock()
		if matched {
			rv.emit(map[string]any{"event": "canceled", "sessionId": sid})
		}
		w.WriteHeader(http.StatusOK)
	})
	return mux
}

func multicastAnnounce(me Peer, announce bool) {
	dest := &net.UDPAddr{IP: net.IPv4(224, 0, 0, 167), Port: 53317}
	msg := me
	msg.Announce = announce
	msg.Announcement = announce
	b, err := json.Marshal(msg)
	if err != nil {
		return
	}
	ips := localPrivateIPs()
	for ip := range ips {
		sock, err := net.DialUDP("udp4", &net.UDPAddr{IP: net.ParseIP(ip)}, dest)
		if err == nil {
			_, _ = sock.Write(b)
			_ = sock.Close()
		}
	}
}

func replyRegisterHTTPS(c tls.Certificate, me Peer, srcIP string, port int, fingerprint string) {
	if port <= 0 || port > 65535 {
		port = 53317
	}
	wantFP := norm(fingerprint)
	tc := &tls.Config{
		GetClientCertificate: func(*tls.CertificateRequestInfo) (*tls.Certificate, error) { return &c, nil },
		MinVersion:           tls.VersionTLS12,
		InsecureSkipVerify:   true,
		VerifyConnection: func(s tls.ConnectionState) error {
			if wantFP != "" && len(s.PeerCertificates) > 0 && digest(s.PeerCertificates[0].Raw) != wantFP {
				return errMismatch
			}
			return nil
		},
	}
	cl := &http.Client{
		Timeout:       3 * time.Second,
		CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse },
		Transport:     &http.Transport{TLSClientConfig: tc},
	}
	defer cl.CloseIdleConnections()
	reply := me
	reply.Announce = false
	reply.Announcement = false
	body, _ := json.Marshal(reply)
	u := fmt.Sprintf("https://%s:%d/api/localsend/v2/register", srcIP, port)
	resp, err := cl.Post(u, "application/json", bytes.NewReader(body))
	if err == nil {
		_, _ = io.Copy(io.Discard, io.LimitReader(resp.Body, 4096))
		_ = resp.Body.Close()
	}
}

func runServe(args []string) error {
	fs := flag.NewFlagSet("serve", flag.ContinueOnError)
	fs.SetOutput(io.Discard)
	port := fs.Int("port", 53317, "listen port")
	dir := fs.String("dir", "", "downloads directory")
	alias := fs.String("alias", "", "device alias")
	auto := fs.Bool("auto", false, "auto accept incoming files")
	if err := fs.Parse(args); err != nil {
		return err
	}

	var outMu sync.Mutex
	emit := func(v any) {
		b, err := json.Marshal(v)
		if err != nil {
			return
		}
		outMu.Lock()
		_, _ = os.Stdout.Write(append(b, '\n'))
		outMu.Unlock()
	}

	saveDir := strings.TrimSpace(*dir)
	if saveDir == "" {
		home, err := os.UserHomeDir()
		if err != nil || home == "" {
			return errors.New("Не удалось определить папку загрузок")
		}
		saveDir = filepath.Join(home, "Downloads")
	}
	if err := os.MkdirAll(saveDir, 0755); err != nil {
		return fmt.Errorf("Не удалось создать папку загрузок: %v", err)
	}

	c, me, err := identityWithAlias(*alias)
	if err != nil {
		return err
	}

	ln, err := net.Listen("tcp4", fmt.Sprintf(":%d", *port))
	if err != nil {
		ln, err = net.Listen("tcp4", ":0")
		if err != nil {
			return fmt.Errorf("Не удалось открыть порт: %v", err)
		}
	}
	defer ln.Close()
	me.Port = ln.Addr().(*net.TCPAddr).Port

	rv := &receiver{
		cert: c,
		me:   me,
		dir:  saveDir,
		emit: emit,
	}
	rv.autoAccept.Store(*auto)

	routes := rv.handler()
	srv := &http.Server{
		ReadHeaderTimeout: 10 * time.Second,
		ReadTimeout:       time.Hour,
		WriteTimeout:      0,
		IdleTimeout:       60 * time.Second,
		MaxHeaderBytes:    16384,
		TLSConfig: &tls.Config{
			Certificates: []tls.Certificate{c},
			MinVersion:   tls.VersionTLS12,
			ClientAuth:   tls.RequestClientCert,
		},
		Handler: http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			host, _, _ := net.SplitHostPort(r.RemoteAddr)
			ip := net.ParseIP(host)
			if !ip.IsPrivate() && !ip.IsLoopback() && !ip.IsLinkLocalUnicast() {
				w.WriteHeader(http.StatusForbidden)
				return
			}
			routes.ServeHTTP(w, r)
		}),
	}
	go func() { _ = srv.ServeTLS(ln, "", "") }()
	defer func() {
		ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
		_ = srv.Shutdown(ctx)
		cancel()
		rv.cleanupActive()
	}()

	dest := &net.UDPAddr{IP: net.IPv4(224, 0, 0, 167), Port: 53317}
	var socks []*net.UDPConn
	myFP := norm(me.Fingerprint)
	localIPs := localPrivateIPs()
	ifaces, _ := net.Interfaces()
	for i := range ifaces {
		if ifaces[i].Flags&net.FlagUp == 0 || ifaces[i].Flags&net.FlagMulticast == 0 {
			continue
		}
		sock, err := net.ListenMulticastUDP("udp4", &ifaces[i], dest)
		if err != nil {
			continue
		}
		socks = append(socks, sock)
		go func(sc *net.UDPConn) {
			buf := make([]byte, 8192)
			for {
				n, src, err := sc.ReadFromUDP(buf)
				if err != nil {
					return
				}
				var p Peer
				if json.Unmarshal(buf[:n], &p) != nil {
					continue
				}
				srcIP := src.IP.String()
				if !src.IP.IsPrivate() || localIPs[srcIP] || norm(p.Fingerprint) == myFP {
					continue
				}
				if p.Announce || p.Announcement {
					go replyRegisterHTTPS(c, me, srcIP, p.Port, p.Fingerprint)
					go multicastAnnounce(me, false)
				}
			}
		}(sock)
	}
	defer func() {
		for _, sc := range socks {
			_ = sc.Close()
		}
	}()

	go multicastAnnounce(me, true)
	stopTicker := make(chan struct{})
	defer close(stopTicker)
	go func() {
		t := time.NewTicker(25 * time.Second)
		defer t.Stop()
		for {
			select {
			case <-t.C:
				multicastAnnounce(me, true)
			case <-stopTicker:
				return
			}
		}
	}()

	emit(map[string]any{
		"event": "ready",
		"alias": me.Alias,
		"ip":    primaryIPv4(),
		"port":  me.Port,
		"dir":   saveDir,
		"auto":  rv.autoAccept.Load(),
	})

	sc := bufio.NewScanner(os.Stdin)
	sc.Buffer(make([]byte, 4096), 65536)
	for sc.Scan() {
		line := strings.TrimSpace(sc.Text())
		if line == "" {
			continue
		}
		var cmd struct {
			Cmd       string `json:"cmd"`
			SessionID string `json:"sessionId"`
			Enabled   bool   `json:"enabled"`
		}
		if json.Unmarshal([]byte(line), &cmd) != nil {
			continue
		}
		switch cmd.Cmd {
		case "accept":
			rv.decide(cmd.SessionID, true)
		case "decline":
			rv.decide(cmd.SessionID, false)
		case "auto":
			rv.autoAccept.Store(cmd.Enabled)
		case "announce":
			go multicastAnnounce(me, true)
		case "stop":
			return nil
		}
	}
	return nil
}

func main() {
	if len(os.Args) >= 2 && os.Args[1] == "serve" {
		if e := runServe(os.Args[2:]); e != nil {
			b, _ := json.Marshal(map[string]any{"event": "error", "error": e.Error()})
			_, _ = os.Stdout.Write(append(b, '\n'))
			os.Exit(1)
		}
		return
	}
	var in struct {
		Peer  Peer
		Files []string
	}
	out := map[string]any{}
	c, me, e := identity()
	if e == nil {
		if len(os.Args) == 2 && os.Args[1] == "scan" {
			out["peers"], e = scan(c, me)
		} else if json.NewDecoder(os.Stdin).Decode(&in) == nil {
			e = send(c, me, in.Peer, in.Files)
		} else {
			e = errors.New("Ошибка запроса")
		}
	}
	if e != nil {
		out["error"] = e.Error()
	}
	json.NewEncoder(os.Stdout).Encode(out)
}
