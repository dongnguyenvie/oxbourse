import type { en } from './en';

export const vi: typeof en = {
  guidelines: 'Nguyên tắc cộng đồng',
  menu: {
    open: 'Tùy chọn khác',
    report: 'Báo cáo {{name}}',
    block: 'Chặn {{name}}',
  },
  block: {
    title: 'Chặn {{name}}?',
    body: 'Hai bạn sẽ không còn thấy nhau ở bất cứ đâu trên Boilerplate và cuộc trò chuyện sẽ kết thúc. Họ sẽ không được thông báo. Không thể hoàn tác.',
    confirm: 'Chặn',
  },
  report: {
    title: 'Báo cáo {{name}}',
    reasonPrompt: 'Có vấn đề gì? Báo cáo của bạn được giữ bí mật.',
    detailsPrompt: 'Bạn muốn cho chúng tôi biết thêm điều gì? (không bắt buộc)',
    detailsRequired: 'Hãy cho chúng tôi biết chuyện gì đã xảy ra.',
    detailsPlaceholder: 'Thêm chi tiết',
    alsoBlocks: '{{name}} cũng sẽ bị chặn: hai bạn sẽ không còn thấy nhau.',
    submit: 'Gửi báo cáo',
    doneTitle: 'Cảm ơn bạn, chúng tôi sẽ xem xét',
    doneBody: '{{name}} đã bị chặn, hai bạn sẽ không còn thấy nhau. Họ sẽ không biết bạn đã báo cáo.',
  },
  reasons: {
    FAKE_PROFILE: 'Hồ sơ giả / không phải người thật',
    INAPPROPRIATE_PHOTOS: 'Ảnh không phù hợp',
    INAPPROPRIATE_MESSAGES: 'Tin nhắn không phù hợp hoặc xúc phạm',
    HARASSMENT: 'Quấy rối hoặc đe dọa',
    SPAM_SCAM: 'Spam, lừa đảo hoặc rao bán',
    UNDERAGE: 'Có vẻ dưới 18 tuổi',
    OFFLINE_BEHAVIOR: 'Hành vi xấu ngoài đời',
    OTHER: 'Lý do khác',
  },
  errors: {
    DETAILS_REQUIRED: 'Hãy cho chúng tôi biết chuyện gì đã xảy ra.',
    RATE_LIMITED: 'Hôm nay bạn đã gửi nhiều báo cáo. Hãy thử lại vào ngày mai.',
  },
  moderationNotice: {
    title: 'Cảnh báo từ đội ngũ kiểm duyệt',
    body: 'Ngày {{date}}, đội ngũ kiểm duyệt nhận thấy tài khoản của bạn có nội dung vi phạm Nguyên tắc cộng đồng. Hãy đọc lại các nguyên tắc và cùng giữ Boilerplate thân thiện, an toàn. Nếu tiếp tục vi phạm, tài khoản có thể bị tạm khóa hoặc bị cấm.',
    guidelines: 'Đọc Nguyên tắc cộng đồng',
    acknowledge: 'Tôi đã hiểu',
  },
};
