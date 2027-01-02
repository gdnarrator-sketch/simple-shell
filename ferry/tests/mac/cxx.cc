// C++ as Mac programs use it: its library, threads and things that are thrown.
#include <iostream>
#include <map>
#include <thread>
#include <vector>
#include <string>
#include <stdexcept>
#include <mutex>
#include <condition_variable>
#include <future>
#include <sstream>
#include <algorithm>
#include <filesystem>
struct Shout { std::string n; ~Shout() { std::cout << "bye " << n << "\n"; } };
struct Odd : std::runtime_error { int k; Odd(int k) : runtime_error("odd one"), k(k) {} };
static int deep(int n) { Shout s{std::to_string(n)}; if (n == 3) throw Odd(7); return deep(n + 1) + 1; }
int main() {
  try { deep(1); } catch (const std::exception &e) { std::cout << "caught " << e.what() << " " << dynamic_cast<const Odd *>(&e)->k << std::endl; }
  try { std::vector<int>(3).at(9); } catch (const std::out_of_range &) { std::cout << "out of range\n"; }
  std::map<std::string, int> m; std::istringstream in("one two one three one two"); for (std::string w; in >> w;) m[w]++; for (auto &[k, v] : m) std::cout << k << "=" << v << " "; std::cout << "\n";
  std::mutex mu; long sum = 0; std::vector<std::thread> t; for (int i = 0; i < 8; i++) t.emplace_back([&, i] { thread_local int own = i; for (int k = 0; k < 1000; k++) { std::lock_guard g(mu); sum += own; } }); for (auto &x : t) x.join(); std::cout << sum << "\n";
  auto f = std::async(std::launch::async, [] { throw 42; return 1; }); try { f.get(); } catch (int i) { std::cout << "thrown across threads: " << i << "\n"; }
  std::cout << std::filesystem::path("/a/b.txt").extension() << " " << 3.25 << "\n"; return 0; }
