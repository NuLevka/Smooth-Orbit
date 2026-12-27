package main

import (
	"crypto/tls"
	"fmt"
	"io"
	"net/http"
	"os"
	"testing"
	"time"
)

func TestInfo(t *testing.T) {
	if os.Getenv("CHECK_PHONE") != "yes" {
		t.Skip()
	}
	c, me, _ := identity()
	ps, e := scan(c, me)
	fmt.Println(ps, e)
	for _, p := range ps {
		if p.Alias != os.Getenv("SMOOTH_TEST_RECEIVER") {
			continue
		}
		cl := http.Client{Timeout: 4 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }, Transport: &http.Transport{TLSClientConfig: &tls.Config{InsecureSkipVerify: true, GetClientCertificate: func(*tls.CertificateRequestInfo) (*tls.Certificate, error) { return &c, nil }, VerifyConnection: func(s tls.ConnectionState) error {
			fmt.Println("cert", digest(s.PeerCertificates[0].Raw))
			if digest(s.PeerCertificates[0].Raw) != norm(p.Fingerprint) {
				return fmt.Errorf("mismatch")
			}
			return nil
		}}}}
		r, e := cl.Get(fmt.Sprintf("https://%s:%d/api/localsend/v2/info", p.IP, p.Port))
		if e != nil {
			t.Error(e)
			continue
		}
		b, _ := io.ReadAll(io.LimitReader(r.Body, 1024))
		r.Body.Close()
		fmt.Println(r.Status, string(b))
	}
}
